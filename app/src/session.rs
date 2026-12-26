//! The session lives in the system keychain, never in a file on disk.

use keyring::{Entry, Error};
use pm_light_core::{
    SessionStore,
    accounts::{Keeper, Known, name_for},
    journal::{self, JournalKey, KEY_BYTES},
    vault,
};
use std::sync::Arc;
use zeroize::Zeroizing;

const SERVICE: &str = crate::guard::IDENTIFIER;
pub const ACCOUNT: &str = "session";
/// Which accounts there are, only while there are several.
pub const ACCOUNTS: &str = "accounts";
pub const ATTEMPTS: &str = "unlock-attempts";
/// Where versions up to 0.6.1 kept the session's key in the clear for Touch ID. Only read about and deleted.
pub const UNLOCK_KEY: &str = "unlock-key";
/// The same key, sealed by the Mac's chip (`touch_id`).
const TOUCH_KEY: &str = "touch-id-key";
/// An entry of its own: the system would stop the start to ask about a key another build made, and every other
/// keychain call would wait behind that question.
pub const JOURNAL_KEY: &str = "journal-key-native";

/// What one account keeps. Wrong app passwords are counted for all of them together, as the password is one.
struct Keychain {
    session: String,
}

/// The name of a keychain error, safe for the journal: its text can name the entry.
pub const fn kind(error: &Error) -> &'static str {
    match error {
        Error::NoEntry => "no entry",
        Error::TooLong(..) => "too long for the system",
        Error::NoStorageAccess(_) => "no access to the store",
        Error::PlatformFailure(_) => "the store failed",
        Error::BadEncoding(_) => "bad encoding",
        Error::Ambiguous(_) => "ambiguous",
        Error::Invalid(..) => "invalid",
        _ => "other",
    }
}

fn entry_for(account: &str) -> Option<Entry> {
    Entry::new(SERVICE, account).ok()
}

impl SessionStore for Keychain {
    fn load(&self) -> Option<String> {
        entry_for(&self.session)?.get_password().ok()
    }

    fn save(&self, value: &str) {
        let saved = entry_for(&self.session).map(|entry| entry.set_password(value));
        if let Some(Err(error)) = saved {
            log::error!("the session could not be kept: {}", kind(&error));
        }
    }

    fn clear(&self) {
        if let Some(entry) = entry_for(&self.session) {
            let _ = entry.delete_credential();
        }
    }

    fn load_attempts(&self) -> Option<String> {
        entry_for(ATTEMPTS)?.get_password().ok()
    }

    fn save_attempts(&self, value: &str) {
        let saved = entry_for(ATTEMPTS).map(|entry| entry.set_password(value));
        if let Some(Err(error)) = saved {
            log::error!("wrong app passwords could not be counted: {}", kind(&error));
        }
    }

    fn clear_attempts(&self) {
        if let Some(entry) = entry_for(ATTEMPTS) {
            let _ = entry.delete_credential();
        }
    }
}

struct AccountList;

impl Keeper for AccountList {
    fn load(&self) -> pm_light_core::Result<Option<Known>> {
        let read = Entry::new(SERVICE, ACCOUNTS).and_then(|entry| entry.get_password());
        match read {
            Ok(text) => serde_json::from_str(&text).map(Some).map_err(pm_light_core::Error::other_from),
            Err(Error::NoEntry) => Ok(None),
            Err(error) => {
                log::error!("the list of accounts could not be read: {}", kind(&error));
                Err(pm_light_core::Error::other(kind(&error)))
            }
        }
    }

    fn save(&self, known: &Known) {
        let Some(entry) = entry_for(ACCOUNTS) else { return };
        // One account where it always was needs no list.
        let kept = if *known == Known::default() {
            entry.delete_credential()
        } else {
            serde_json::to_string(known).map_or(Ok(()), |text| entry.set_password(&text))
        };
        if let Err(error) = kept
            && !matches!(error, Error::NoEntry)
        {
            log::error!("the list of accounts could not be kept: {}", kind(&error));
        }
    }
}

/// Apart from the session: signing out must not cost the record of what went wrong.
pub fn journal_key() -> Option<JournalKey> {
    let entry = entry_for(JOURNAL_KEY)?;
    match entry.get_secret() {
        Ok(stored) => {
            let stored = Zeroizing::new(stored);
            let bytes: [u8; KEY_BYTES] = stored.as_slice().try_into().ok()?;
            Some(Zeroizing::new(bytes))
        }
        Err(Error::NoEntry) => {
            let key = journal::new_key();
            entry.set_secret(key.as_slice()).ok()?;
            Some(key)
        }
        Err(_) => None,
    }
}

pub fn keychain(slot: &str) -> Arc<dyn SessionStore> {
    Arc::new(Keychain { session: name_for(slot, ACCOUNT) })
}

pub fn account_list() -> Arc<dyn Keeper> {
    Arc::new(AccountList)
}

/// Turning Touch ID off, or the end of what it opened.
pub fn forget_unlock_key() {
    for name in [UNLOCK_KEY, TOUCH_KEY] {
        if let Some(entry) = entry_for(name) {
            let _ = entry.delete_credential();
        }
    }
}

/// Whether an earlier version kept the key that opens the session beside it, for whoever could read the keychain.
pub fn left_unlock_key() -> bool {
    has(UNLOCK_KEY)
}

pub fn has_touch_id() -> bool {
    has(TOUCH_KEY)
}

fn has(name: &str) -> bool {
    entry_for(name).is_some_and(|entry| !matches!(entry.get_secret(), Err(Error::NoEntry)))
}

/// Keeps `key` for Touch ID in place of any before it. Asks for no finger.
pub fn seal_for_touch_id(key: &vault::VaultKey) -> bool {
    forget_unlock_key();
    touch_id::seal(key).is_some_and(|kept| entry_for(TOUCH_KEY).is_some_and(|entry| entry.set_password(&kept).is_ok()))
}

/// Asks for the finger. What opens nothing any more is forgotten.
pub fn open_with_touch_id(reason: &str) -> Result<vault::VaultKey, Refusal> {
    let kept = entry_for(TOUCH_KEY).and_then(|entry| entry.get_password().ok()).ok_or(Refusal::ForGood)?;
    touch_id::open(&kept, reason).inspect_err(|refusal| {
        if *refusal == Refusal::ForGood {
            forget_unlock_key();
        }
    })
}

/// Why Touch ID gave no key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The person said no, or the system could not ask, as with the lid closed.
    NotNow,
    /// What was kept opens nothing any more: the fingers changed, or it comes from another Mac.
    ForGood,
}

#[cfg(target_os = "macos")]
pub mod touch_id;

#[cfg(not(target_os = "macos"))]
pub mod touch_id {
    use super::Refusal;
    use pm_light_core::vault::VaultKey;

    pub const fn available() -> bool {
        false
    }

    pub const fn seal(_: &VaultKey) -> Option<String> {
        None
    }

    pub const fn open(_: &str, _: &str) -> Result<VaultKey, Refusal> {
        Err(Refusal::ForGood)
    }
}
