//! The saved session: keeping it in the system's secret store, reopening it, and forgetting it with all that came with it.

use super::{
    AuthStep, Deserialize, Ending, Engine, Error, Link, LockState, Result, STANDARD, Serialize, Service, Session,
    SessionChange, Stage, Zeroizing, mail_store, on_worker, vault,
};

/// Whose account it is, for the list of accounts: known before its keys are open.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
pub struct Who {
    #[serde(default)]
    pub name: String,
    pub email: String,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct SavedSession {
    pub(super) session: Session,
    /// Enough to read mail, not to log in.
    pub(super) key_secret: Zeroizing<String>,
    /// Opens the mail kept on disk. Here it is sealed with the session, and goes with it.
    #[serde(default)]
    pub(super) store_key: Option<Zeroizing<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) who: Option<Who>,
}

impl Service {
    pub(super) fn session_changed(&self, change: &SessionChange<'_>) {
        match change {
            SessionChange::Renewed(session) => self.persist(session),
            SessionChange::Ended(_) => self.forget_everything(),
        }
    }

    /// However the session ended, by choice or because it was revoked from elsewhere, nothing of
    /// the account stays behind: not on disk, and not in this process.
    pub(super) fn forget_everything(&self) {
        let _nothing_saved_meanwhile = self.rest.saving.lock();
        self.wipe_memory();
        if let Some(dir) = self.mail_dir.lock().as_ref() {
            mail_store::erase(dir);
        }
        *self.lock.lock() = LockState::default();
        // Whoever signs in next has categories of their own.
        *self.categories.write() = crate::categories::Categories::default();
        self.store.clear();
        self.reset_attempts();
        self.cancel_login();
    }

    /// Everything of the account held by this process: secrets are overwritten, mail is released.
    pub(super) fn wipe_memory(&self) {
        self.rest.nothing_open();
        *self.view.lock() = crate::view::View::default();
        *self.key_secret.lock() = None;
        *self.mail_store.write() = None;
        *self.store_key.lock() = None;
        self.crypto.forget_keys();
        self.addresses.write().clear();
        self.sender_keys.lock().clear();
        self.mime_files.lock().clear();
        self.opened.lock().clear();
        self.threads.lock().clear();
        self.lists_read.lock().forget();
        self.logos.lock().clear();
        self.staged.lock().clear();
        *self.last_counts.lock() = None;
    }

    /// With the keys open, all of the session is kept. With the tokens alone, as while the account rests or is only
    /// being opened, new tokens go into what is kept already. With neither, nothing may be kept: the app is locked.
    pub(super) fn persist(&self, session: &Session) {
        let _one_at_a_time = self.rest.saving.lock();
        self.keep(session);
    }

    /// `persist`, for a caller that holds `saving` already.
    pub(super) fn keep(&self, session: &Session) {
        if self.rest.given_up() {
            return;
        }
        let open = self.key_secret.lock().as_ref().map(|secret| Zeroizing::new(STANDARD.encode(secret.as_slice())));
        let saved = match open {
            Some(key_secret) => {
                let store_key =
                    self.store_key.lock().as_ref().map(|key| Zeroizing::new(STANDARD.encode(key.as_slice())));
                Some(SavedSession { session: session.clone(), key_secret, store_key, who: self.who() })
            }
            None if self.rest.tokens_alone() => {
                self.read_saved().map(|saved| SavedSession { session: session.clone(), ..saved })
            }
            None => None,
        };
        if let Some(saved) = saved {
            self.write_saved(saved);
        }
    }

    /// What is kept, opened with the app password's key where it is sealed.
    pub(super) fn read_saved(&self) -> Option<SavedSession> {
        let text = Zeroizing::new(self.store.load()?);
        serde_json::from_slice(&self.unsealed(&text)?).ok()
    }

    /// `None` when it is sealed and this process does not hold the key.
    fn unsealed(&self, text: &str) -> Option<Zeroizing<Vec<u8>>> {
        let Ok(envelope) = serde_json::from_str::<vault::Envelope>(text) else {
            return Some(Zeroizing::new(text.as_bytes().to_vec()));
        };
        let key = self.lock_key()?;
        vault::open(&key, &envelope).ok()
    }

    /// Windows keeps only so much in one entry, so a name too long for it is left out: it is shown in a list, and the
    /// session is what the person needs.
    pub(super) fn write_saved(&self, mut saved: SavedSession) {
        let Some(mut value) = self.sealed(&saved) else { return };
        if !fits_windows(&value) {
            log::warn!("the saved session is longer than Windows keeps: {} characters", value.len());
            saved.who = None;
            let Some(shorter) = self.sealed(&saved) else { return };
            value = shorter;
        }
        self.store.save(&value);
    }

    fn sealed(&self, saved: &SavedSession) -> Option<Zeroizing<String>> {
        let plain = serde_json::to_string(saved).map(Zeroizing::new).ok()?;
        let lock = self.lock.lock();
        let sealed = lock.key.as_ref().map(|key| vault::seal(key, &lock.salt, plain.as_bytes()));
        drop(lock);
        match sealed {
            Some(envelope) => serde_json::to_string(&envelope.ok()?).map(Zeroizing::new).ok(),
            None => Some(plain),
        }
    }

    /// The start of the app: a saved session Proton cannot answer for yet is waited on, not lost.
    pub async fn reopen(&self) -> AuthStep {
        // The page came back after resting: nothing here ever closed.
        if self.key_secret.lock().is_some() {
            return AuthStep::Ready;
        }
        match self.restore().await {
            Ok(step) => step,
            // Locked while Proton was asked: it is the password that is waited for now.
            Err(_) if self.lock_key().is_none() && self.app_lock_enabled() => AuthStep::Locked,
            Err(error) => AuthStep::Waiting { link: error.link().unwrap_or(Link::Unavailable) },
        }
    }

    /// Reopens the last session. Only Proton's refusal forgets it: a machine that starts offline,
    /// or a bad minute on Proton's side, must find the account still there.
    pub async fn restore(&self) -> Result<AuthStep> {
        self.reach(Stage::Session);
        let store = self.store.clone();
        // On a worker: this call lasts for as long as the system's question stays unanswered.
        let Some(saved) = on_worker(move || Ok(store.load())).await?.map(Zeroizing::new) else {
            return Ok(AuthStep::Credentials);
        };
        match self.unsealed(&saved) {
            Some(plain) => self.resume(&plain).await,
            None => Ok(AuthStep::Locked),
        }
    }

    pub(super) async fn resume(&self, plain: &[u8]) -> Result<AuthStep> {
        let Ok(saved) = serde_json::from_slice::<SavedSession>(plain) else {
            self.store.clear();
            return Ok(AuthStep::Credentials);
        };
        let Ok(secret) = STANDARD.decode(saved.key_secret.as_bytes()).map(Zeroizing::new) else {
            self.store.clear();
            return Ok(AuthStep::Credentials);
        };
        log::info!("reopening the saved session");
        let opening = self.rest.with_tokens_alone();
        self.rest.known_as(saved.who);
        // Tokens this process holds already are as new as the kept ones, or newer.
        if self.client.session().is_none() {
            self.client.take_up(saved.session.clone());
        }
        self.reach(Stage::Connecting);
        let reopened = async {
            let (keys, rows) = self.fetch_key_material().await?;
            self.reach(Stage::Keys);
            self.open(keys, rows, secret, saved.store_key.as_ref().and_then(|text| store_key(text)), opening).await
        };
        match reopened.await {
            Ok(()) => {
                log::info!("the session is open");
                Ok(AuthStep::Ready)
            }
            Err(Error::SessionEnded) => Ok(AuthStep::Credentials),
            // The saved secret no longer opens the keys, and no amount of waiting will change that.
            Err(Error::Crypto(_)) => {
                log::warn!("the saved secret no longer opens the keys");
                self.client.end_session(Ending::Refused);
                Ok(AuthStep::Credentials)
            }
            Err(error) => {
                log::warn!("the session waits: {}", error.kind());
                Err(error)
            }
        }
    }
}

fn fits_windows(value: &str) -> bool {
    value.encode_utf16().count() * 2 <= crate::WINDOWS_CREDENTIAL_BYTES
}

pub(super) fn store_key(text: &str) -> Option<mail_store::StoreKey> {
    let bytes = Zeroizing::new(STANDARD.decode(text.as_bytes()).ok()?);
    <[u8; mail_store::KEY_BYTES]>::try_from(bytes.as_slice()).ok().map(Zeroizing::new)
}
