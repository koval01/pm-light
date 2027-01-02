//! Asking Proton for somebody's keys, to write to them or to check what they signed.

use super::super::{Error, Result, Service, encoded, on_worker, send};
use crate::crypto::theirs::{AllKeys, Purpose, Theirs, their_keys};

/// Proton's answer about someone whose domain is not kept at Proton (`KEY_GET_DOMAIN_EXTERNAL`).
const DOMAIN_ELSEWHERE: i64 = 33103;

impl Service {
    /// Someone's keys at Proton. Never others: to find those, Proton asks the server of the person's domain, which
    /// would so learn that a letter is being read or written.
    pub(in crate::service) async fn keys_of(&self, email: &str, purpose: Purpose) -> Result<Theirs> {
        match self.named_keys(email).await? {
            Some(answer) => on_worker(move || their_keys(answer, purpose)).await,
            None => Ok(Theirs::Outside),
        }
    }

    /// All that Proton names for someone, or nothing for someone whose domain is elsewhere.
    pub(in crate::service) async fn named_keys(&self, email: &str) -> Result<Option<AllKeys>> {
        let path = format!("/core/v4/keys/all?InternalOnly=1&Email={}", encoded(email));
        match self.client.get::<AllKeys>(&path).await {
            Ok(answer) => Ok(Some(answer)),
            Err(Error::Api { code: DOMAIN_ELSEWHERE, .. }) => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// Who may vouch for this sender. A failed lookup means "unknown", not "forged", and is not remembered: the next
    /// letter asks again.
    pub(in crate::service) async fn sender_keys_of(&self, email: &str) -> Vec<String> {
        let key = email.to_lowercase();
        if let Some(known) = self.sender_keys.lock().get(&key) {
            return known.clone();
        }
        let keys = match self.keys_of(email, Purpose::Verifying).await {
            Ok(Theirs::Inside(keys)) => send::trusted_keys_of(&keys),
            Ok(Theirs::EncryptionOff | Theirs::Outside) => Vec::new(),
            Err(_) => return Vec::new(),
        };
        self.sender_keys.lock().insert(key, keys.clone());
        keys
    }
}

#[cfg(test)]
mod tests;
