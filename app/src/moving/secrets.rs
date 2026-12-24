//! The entries in the system's secret store under the former name.

use super::{FORMER, session};
use crate::guard::IDENTIFIER;
use keyring::{Entry, Error};
use pm_light_core::accounts::{Known, name_for};
use zeroize::Zeroizing;

type Answer<T> = Result<T, &'static str>;
type Secret = Zeroizing<Vec<u8>>;

/// The system's secret store, as far as the move needs it. An error is a fixed word, safe for the journal.
pub trait Store {
    fn read(&self, service: &str, name: &str) -> Answer<Option<Secret>>;
    fn write(&self, service: &str, name: &str, secret: &[u8]) -> Answer<()>;
    /// An entry that is not there counts as deleted.
    fn delete(&self, service: &str, name: &str) -> Answer<()>;
}

pub struct SystemStore;

fn entry(service: &str, name: &str) -> Answer<Entry> {
    Entry::new(service, name).map_err(|error| session::kind(&error))
}

impl Store for SystemStore {
    fn read(&self, service: &str, name: &str) -> Answer<Option<Secret>> {
        match entry(service, name)?.get_secret() {
            Ok(secret) => Ok(Some(Zeroizing::new(secret))),
            Err(Error::NoEntry) => Ok(None),
            Err(error) => Err(session::kind(&error)),
        }
    }

    fn write(&self, service: &str, name: &str, secret: &[u8]) -> Answer<()> {
        entry(service, name)?.set_secret(secret).map_err(|error| session::kind(&error))
    }

    fn delete(&self, service: &str, name: &str) -> Answer<()> {
        match entry(service, name)?.delete_credential() {
            Ok(()) | Err(Error::NoEntry) => Ok(()),
            Err(error) => Err(session::kind(&error)),
        }
    }
}

/// Everything kept under the former name. The count of wrong app passwords comes first, so that no session is ever
/// under the present name without it.
pub fn read(store: &impl Store) -> Answer<Vec<(String, Secret)>> {
    let mut kept = Vec::new();
    let mut names = vec![session::ATTEMPTS.to_string(), session::ACCOUNTS.to_string()];
    let list = store.read(FORMER, session::ACCOUNTS)?;
    let known: Known = list.and_then(|text| serde_json::from_slice(&text).ok()).unwrap_or_default();
    names.extend(std::iter::once(&known.open).chain(&known.beside).map(|slot| name_for(slot, session::ACCOUNT)));
    names.push(session::UNLOCK_KEY.to_string());
    for name in names {
        if let Some(secret) = store.read(FORMER, &name)? {
            kept.push((name, secret));
        }
    }
    Ok(kept)
}

/// Writes each under the present name and reads it back. When one fails, those written here go again: the earlier
/// version may still be used, and an old copy must not stand in the way of the next try.
pub fn write(store: &impl Store, kept: &[(String, Secret)]) -> Answer<()> {
    let mut written = Vec::new();
    let done = kept.iter().try_for_each(|(name, secret)| {
        if store.read(IDENTIFIER, name)?.is_some() {
            return Ok(());
        }
        written.push(name);
        store.write(IDENTIFIER, name, secret)?;
        let copy = store.read(IDENTIFIER, name)?;
        if copy.as_ref() == Some(secret) { Ok(()) } else { Err("the copy differs") }
    });
    if done.is_err() {
        for name in written {
            let _ = store.delete(IDENTIFIER, name);
        }
    }
    done
}

/// The journal's key, which opens nothing once the former journals are gone. On macOS it stays: deleting an entry there
/// reads it first, so the system would ask about it, and the start would wait on a question that matters to no one.
#[cfg(not(target_os = "macos"))]
fn delete_journal_key(store: &impl Store) {
    let _ = store.delete(FORMER, session::JOURNAL_KEY);
}

/// Deletes what was taken over. False when a secret is still there. The last one goes first and
/// nothing after a refusal, so that the list of accounts is there as long as one of their sessions is.
pub fn delete(store: &impl Store, kept: &[(String, Secret)]) -> bool {
    #[cfg(not(target_os = "macos"))]
    delete_journal_key(store);
    let done = kept.iter().rev().try_for_each(|(name, _)| store.delete(FORMER, name));
    if let Err(what) = done {
        log::warn!("a former secret could not be deleted: {what}");
    }
    done.is_ok()
}

/// Deletes what is there, whether or not it can be read.
pub fn forget(store: &impl Store) {
    #[cfg(not(target_os = "macos"))]
    delete_journal_key(store);
    let names = [session::ACCOUNT, session::ACCOUNTS, session::ATTEMPTS, session::UNLOCK_KEY];
    for name in names {
        if let Err(what) = store.delete(FORMER, name) {
            log::warn!("a former secret could not be deleted: {what}");
        }
    }
}
