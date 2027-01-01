//! New tokens for a session: when Proton refuses the old ones (`Client::refresh`), and on purpose for CI's own session.

use super::{
    Client, Ending, Error, Options, REFRESH_PATH, REFUSAL_RECHECK, Result, Session, SessionChange,
    answers::refuses_session, random_hex,
};
use reqwest::Method;
use serde::Deserialize;
use serde_json::json;
use std::sync::atomic::Ordering;
use tokio::task::JoinHandle;
use zeroize::{Zeroize, ZeroizeOnDrop};

impl Client {
    /// Tokens read back from where they are kept, which need not be kept again.
    pub(crate) fn take_up(&self, session: Session) {
        *self.session.lock() = Some(session);
    }

    /// Renews the tokens now, expired or not: for a session of CI's own, which each run starts afresh and hands back.
    /// A borrower that may not refresh may not do this either.
    pub async fn renew_now(&self) -> Result<()> {
        if self.refresh_forbidden.load(Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }
        let _guard = self.refreshing.lock().await;
        let session = self.session().ok_or(Error::SessionEnded)?;
        self.renew(&session).await
    }

    pub(super) async fn renew(&self, session: &Session) -> Result<()> {
        let options = Options {
            body: Some(json!({
                "UID": session.uid,
                "RefreshToken": session.refresh_token,
                "AccessToken": session.access_token,
                "ResponseType": "token",
                "GrantType": "refresh_token",
                "RedirectURI": "https://protonmail.ch",
                "State": random_hex(),
            })),
            ..Default::default()
        };
        let tokens: Tokens = Self::parse(self.call(Method::POST, REFRESH_PATH, options).await?)?;
        let new = Session {
            uid: session.uid.clone(),
            access_token: tokens.access_token.clone(),
            refresh_token: tokens.refresh_token.clone(),
            password_mode: session.password_mode,
        };
        if !self.replace(session, Some(new.clone())) {
            log::info!("new tokens came for a session no longer here, and are dropped");
            return Err(Error::Cancelled);
        }
        log::info!("the access token was renewed");
        self.tell(SessionChange::Renewed(&new));
        Ok(())
    }

    /// Puts `new` in the place of `old` in one step, if `old` is still there. Locked, signed out or signed in to another
    /// account meanwhile: nothing of the old account may come back, and nothing of the new one may be lost.
    fn replace(&self, old: &Session, new: Option<Session>) -> bool {
        let mut held = self.session.lock();
        let still_there = held.as_ref() == Some(old);
        if still_there {
            *held = new;
        }
        drop(held);
        still_there
    }

    /// `refresh` as a task of its own. Proton may take the old tokens back as soon as it hears of this, so a request given
    /// up midway must not take the new ones with it.
    pub(super) fn refresh_apart(&self, used: Session) -> JoinHandle<Result<()>> {
        let me = self.me.upgrade();
        tokio::spawn(async move {
            match me {
                Some(client) => client.refresh(&used).await,
                None => Err(Error::Cancelled),
            }
        })
    }

    /// Concurrent 401s share one round trip: whoever waited finds the token already new. Signing out does not stop it:
    /// with an expired token Proton would refuse the sign-out too.
    async fn refresh(&self, used: &Session) -> Result<()> {
        let _guard = self.refreshing.lock().await;
        let Some(session) = self.session() else {
            return Err(Error::SessionEnded);
        };
        if session.uid != used.uid {
            return Err(Error::Cancelled);
        }
        if session.access_token != used.access_token {
            return Ok(());
        }
        log::info!("the access token expired, renewing it");
        match self.renew(&session).await {
            Err(error) if refuses_session(&error) => self.confirm_refusal(&session).await,
            other => other.inspect_err(|error| log::warn!("no new token yet: {}", error.kind())),
        }
    }

    /// Only a second refusal ends the session. Losing the network, or Proton having a bad moment,
    /// leaves it as it is: the next request tries again.
    async fn confirm_refusal(&self, session: &Session) -> Result<()> {
        if self.leaving.load(Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }
        log::warn!("Proton refused the token, asking once more");
        tokio::time::sleep(REFUSAL_RECHECK).await;
        // Locked or signed out meanwhile: this is no longer the session in question.
        if self.session().as_ref() != Some(session) || self.leaving.load(Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }
        match self.renew(session).await {
            Err(error) if refuses_session(&error) => {
                // The answer took its time, and may be about a session that is no longer here.
                if self.leaving.load(Ordering::Relaxed) || !self.replace(session, None) {
                    return Err(Error::Cancelled);
                }
                log::warn!("Proton refused the token twice, the session is over");
                self.forget_answers();
                self.tell(SessionChange::Ended(Ending::Refused));
                Err(Error::SessionEnded)
            }
            other => other,
        }
    }
}

#[derive(Deserialize, Zeroize, ZeroizeOnDrop)]
#[serde(rename_all = "PascalCase")]
struct Tokens {
    access_token: String,
    refresh_token: String,
}

#[cfg(test)]
mod tests;
