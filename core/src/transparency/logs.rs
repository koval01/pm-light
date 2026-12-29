//! The public Certificate Transparency logs whose word counts. `scripts/ct-logs.py` renews the list for a release.

use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Deserialize;
use std::{collections::HashMap, sync::LazyLock};

/// How long a list may be trusted, in seconds, as in Proton's web client. After that a new log could be missing, and
/// an honest certificate would look like a false one.
const LASTS: u64 = 70 * 24 * 60 * 60;

static BUILT_IN: LazyLock<Logs> = LazyLock::new(|| Logs::read(include_str!("logs.json")).unwrap_or_default());

/// The logs' keys on the curve P-256, by the logs' numbers.
#[derive(Debug, Default)]
pub struct Logs {
    published: u64,
    keys: HashMap<[u8; 32], Vec<u8>>,
}

impl Logs {
    #[must_use]
    pub fn built_in() -> &'static Self {
        &BUILT_IN
    }

    /// Whether the list still says which logs there are. `now` is in seconds since 1970.
    pub(super) const fn is_fresh(&self, now: u64) -> bool {
        now.saturating_sub(self.published) <= LASTS
    }

    pub(super) fn key(&self, log: &[u8; 32]) -> Option<&[u8]> {
        self.keys.get(log).map(Vec::as_slice)
    }

    pub(super) fn read(text: &str) -> Option<Self> {
        #[derive(Deserialize)]
        struct Listed {
            published: String,
            logs: Vec<Log>,
        }
        #[derive(Deserialize)]
        struct Log {
            id: String,
            point: String,
        }
        let listed: Listed = serde_json::from_str(text).ok()?;
        let keys = listed
            .logs
            .iter()
            .map(|log| Some((STANDARD.decode(&log.id).ok()?.try_into().ok()?, STANDARD.decode(&log.point).ok()?)));
        let published: jiff::Timestamp = listed.published.parse().ok()?;
        Some(Self { published: published.as_second().try_into().ok()?, keys: keys.collect::<Option<_>>()? })
    }
}

#[cfg(test)]
pub(crate) mod tests;
