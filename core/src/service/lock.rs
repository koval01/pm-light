//! The app password: sealing the saved session, and what stands in the way of guessing it.

use super::{
    AuthStep, Error, Instant, Latency, Result, Service, Value, WRONG_PASSWORD_PAUSE, Zeroizing, now_seconds, on_worker,
    saved::SavedSession, vault,
};
use std::sync::atomic::{AtomicU64, Ordering};

/// The number of the next app password set or taken away, on all accounts together. Zero is no change at all.
static CHANGES: AtomicU64 = AtomicU64::new(1);

/// While set, whatever is saved is sealed under this key. Gone from memory whenever the app locks.
///
/// Given to the other accounts as it was put in place on one: what that one holds later may be another's, or nothing.
#[derive(Clone, Default)]
pub struct LockState {
    pub(super) key: Option<vault::VaultKey>,
    pub(super) salt: Vec<u8>,
    /// Which change of the app password brought it, so that the newest stays. Zero where it was only opened again.
    pub(super) change: u64,
}

impl Service {
    /// The lock the person chose just now, on this account. Called with `saving` held, as `follow_lock` looks.
    fn change_lock(&self, key: Option<vault::VaultKey>, salt: Vec<u8>) -> LockState {
        let change = CHANGES.fetch_add(1, Ordering::SeqCst);
        let lock = LockState { key, salt, change };
        self.rest.newest_lock(change);
        *self.lock.lock() = lock.clone();
        lock
    }

    pub fn app_lock_enabled(&self) -> bool {
        self.store.load().is_some_and(|saved| serde_json::from_str::<vault::Envelope>(&saved).is_ok())
    }

    /// Gives the lock that now seals this account, for the others to take.
    pub async fn set_app_password(&self, password: &str) -> Result<LockState> {
        let since = self.rest.since();
        let salt = vault::new_salt();
        let phrase = Zeroizing::new(password.to_string());
        let key = on_worker(move || vault::derive_key(&phrase, &salt)).await?;
        // Held to the end: an app locked meanwhile must not get a key back.
        let _nothing_let_go_meanwhile = self.rest.saving.lock();
        if !self.rest.still(since) {
            return Err(Error::Cancelled);
        }
        let session = self.client.session().ok_or_else(|| Error::other("Sign in first"))?;
        let lock = self.change_lock(Some(key), salt.to_vec());
        self.keep(&session);
        Ok(lock)
    }

    /// The mail on disk goes, and what is read from now on is sealed with a new key: the former one may have been read
    /// by someone else, from a session that opened with a key lying beside it.
    pub(crate) fn renew_mail_key(&self) {
        let _nothing_saved_meanwhile = self.rest.saving.lock();
        *self.mail_store.write() = None;
        *self.store_key.lock() = None;
        if let Some(dir) = self.mail_dir.lock().as_ref() {
            crate::mail_store::erase(dir);
        }
        if self.key_secret.lock().is_some() {
            self.open_mail_store();
            if let Some(session) = self.client.session() {
                self.keep(&session);
            }
        } else if let Some(saved) = self.read_saved() {
            self.write_saved(SavedSession { store_key: None, ..saved });
        }
    }

    /// Gives the lock that is left, which is none, for the others to take.
    pub async fn remove_app_password(&self, password: &str) -> Result<LockState> {
        let since = self.rest.since();
        self.try_password(password).await?;
        // As when one is set: an app locked meanwhile, or an account that went to rest, keeps its password.
        let _nothing_let_go_meanwhile = self.rest.saving.lock();
        if !self.rest.still(since) {
            return Err(Error::Cancelled);
        }
        let session = self.client.session().ok_or_else(|| Error::other("Sign in first"))?;
        let none = self.change_lock(None, Vec::new());
        self.keep(&session);
        Ok(none)
    }

    pub(super) async fn check_password(
        &self,
        password: &str,
    ) -> Result<(vault::VaultKey, Zeroizing<Vec<u8>>, Vec<u8>)> {
        let saved = self.store.load().ok_or(Error::WrongPassword)?;
        let envelope: vault::Envelope = serde_json::from_str(&saved).map_err(|_| Error::WrongPassword)?;
        let salt = vault::salt_of(&envelope)?;
        let (phrase, for_key) = (Zeroizing::new(password.to_string()), salt.clone());
        let key = on_worker(move || vault::derive_key(&phrase, &for_key)).await?;
        let plain = vault::open(&key, &envelope)?;
        Ok((key, plain, salt))
    }

    pub(super) fn with_attempts<T>(&self, use_them: impl FnOnce(&mut vault::Attempts) -> T) -> T {
        let mut attempts = self.attempts.lock();
        // Read each time: the accounts share one password and one count, and another may have added to it.
        let saved = self.store.load_attempts().and_then(|value| serde_json::from_str(&value).ok());
        if saved.is_some() {
            *attempts = saved;
        }
        use_them(attempts.get_or_insert_default())
    }

    pub(super) fn reset_attempts(&self) {
        *self.attempts.lock() = Some(vault::Attempts::default());
        self.store.clear_attempts();
    }

    /// Seconds until a password may be tried again. Touch ID is not held back: the system guards it.
    pub fn unlock_wait(&self) -> u64 {
        self.with_attempts(|attempts| attempts.wait(now_seconds()))
    }

    /// Argon2 already costs a guesser; the pause and the freezes stop one at the keyboard.
    pub(super) async fn try_password(&self, password: &str) -> Result<(vault::VaultKey, Zeroizing<Vec<u8>>, Vec<u8>)> {
        let _one_at_a_time = self.password_gate.lock().await;
        let seconds = self.unlock_wait();
        if seconds > 0 {
            return Err(Error::TooManyAttempts { seconds });
        }
        let result = self.check_password(password).await;
        match &result {
            Ok(_) => self.reset_attempts(),
            Err(Error::WrongPassword) => {
                self.with_attempts(|attempts| {
                    attempts.failed(now_seconds());
                    if let Ok(value) = serde_json::to_string(attempts) {
                        self.store.save_attempts(&value);
                    }
                });
                log::warn!("a wrong app password");
                tokio::time::sleep(WRONG_PASSWORD_PAUSE).await;
            }
            Err(_) => {}
        }
        result
    }

    pub async fn unlock_app(&self, password: &str) -> Result<AuthStep> {
        let (key, plain, salt) = self.try_password(password).await?;
        *self.lock.lock() = LockState { key: Some(key), salt, change: 0 };
        self.resume(&plain).await
    }

    /// Touch ID hands the key back from the keychain, after the system confirmed the person.
    pub async fn unlock_with_key(&self, key: vault::VaultKey) -> Result<AuthStep> {
        let saved = self.store.load().ok_or(Error::WrongPassword)?;
        let envelope: vault::Envelope = serde_json::from_str(&saved).map_err(|_| Error::WrongPassword)?;
        let plain = vault::open(&key, &envelope)?;
        *self.lock.lock() = LockState { key: Some(key), salt: vault::salt_of(&envelope)?, change: 0 };
        self.reset_attempts();
        self.resume(&plain).await
    }

    /// Sealed, with no key here: the app was locked.
    pub(crate) fn is_locked(&self) -> bool {
        self.lock_key().is_none() && self.app_lock_enabled()
    }

    pub fn lock_key(&self) -> Option<vault::VaultKey> {
        self.lock.lock().key.clone()
    }

    /// Clears the process, and leaves the sealed session where it is. Returns false if no password
    /// is set: then nothing could bring the session back, so nothing is touched.
    pub fn lock_now(&self) -> bool {
        // Held to the end: a session being saved now must not find the key gone and go down unsealed.
        let _nothing_saved_meanwhile = self.rest.saving.lock();
        if self.lock.lock().key.is_none() {
            return false;
        }
        // The secret goes first: a token refresh landing now must not save the session unsealed.
        log::info!("locking");
        self.wipe_memory();
        *self.lock.lock() = LockState::default();
        self.client.drop_session();
        true
    }

    /// For a forgotten app password. The session stays open on Proton's side until revoked there.
    pub fn forget_locked_session(&self) {
        log::info!("giving up the saved session");
        self.client.set_session(None);
    }

    /// Whether Proton answers at all. No session, no account: only what the connection is doing.
    pub async fn ping(&self) -> Result<()> {
        self.client.get::<Value>("/tests/ping").await.map(drop)
    }

    /// Whether the DNS server answers, for telling a network that blocks it from a Proton that is silent.
    pub async fn ask_dns(&self) -> Result<()> {
        self.client.dns()?.ping().await
    }

    /// Asked twice and the faster counts: the first may have to open a connection, and this is
    /// meant to show the road and not the handshake.
    pub async fn latency(&self) -> Latency {
        async fn fastest<F: Future<Output = Result<()>>>(probe: impl Fn() -> F) -> Option<u32> {
            let mut best = None;
            for _ in 0..2 {
                let started = Instant::now();
                probe().await.ok()?;
                let taken = u32::try_from(started.elapsed().as_millis()).unwrap_or(u32::MAX);
                best = Some(best.map_or(taken, |known: u32| known.min(taken)));
            }
            best
        }
        let dns = self.client.dns().ok();
        let dns_ping = || async {
            match &dns {
                Some(dns) => dns.ping().await,
                None => Err(Error::Network("no way chosen".to_string())),
            }
        };
        let (proton, dns_took) = futures::join!(fastest(|| self.ping()), fastest(dns_ping));
        Latency { proton, dns: dns_took }
    }

    pub fn forbid_token_refresh(&self) {
        self.client.forbid_refresh();
    }

    /// New tokens now, saved through the store as any renewal is: see `Client::renew_now`.
    pub async fn renew_session(&self) -> Result<()> {
        self.client.renew_now().await
    }

    /// For a check that clicks anywhere: nothing of the account may change, on the server or on this machine.
    pub fn forbid_changes(&self) {
        self.client.forbid_changes();
    }

    pub fn record_requests(&self) -> std::sync::Arc<crate::request_log::RequestLog> {
        self.client.record_requests()
    }

    pub fn is_signed_in(&self) -> bool {
        self.client.session().is_some() && self.key_secret.lock().is_some()
    }
}

#[cfg(test)]
mod tests;
