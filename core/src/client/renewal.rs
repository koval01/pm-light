//! New tokens for a session: when Proton refuses the old ones (`Client::refresh`), and on purpose for CI's own session.

use super::{Client, Error, Options, REFRESH_PATH, Result, Session, random_hex};
use reqwest::Method;
use serde::Deserialize;
use serde_json::json;
use std::sync::atomic::Ordering;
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
        // Locked meanwhile: nothing of the account may come back into this process.
        if self.session().is_none() {
            return Ok(());
        }
        log::info!("the access token was renewed");
        self.set_session(Some(Session {
            uid: session.uid.clone(),
            access_token: tokens.access_token.clone(),
            refresh_token: tokens.refresh_token.clone(),
            password_mode: session.password_mode,
        }));
        Ok(())
    }
}

#[derive(Deserialize, Zeroize, ZeroizeOnDrop)]
#[serde(rename_all = "PascalCase")]
struct Tokens {
    access_token: String,
    refresh_token: String,
}
