//! When each list was last read from Proton, so that a folder opened again a moment later is shown as it was read
//! instead of being asked for again. A double click on a folder, or going to another and straight back, asked for the
//! same list twice within a second. A list stands only while nothing could have changed it: no change was asked of
//! Proton since it was read, and the mail check found nothing new.

use super::Service;
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

/// How long a list read from Proton is shown again without asking: shorter than a person takes to change anything.
pub const STANDS_FOR: Duration = Duration::from_secs(2);

/// Each place's last reading: when it came, and how many changes had been asked when it was sent.
#[derive(Default)]
pub struct ListsRead {
    read: HashMap<String, (Instant, u64)>,
}

impl ListsRead {
    pub fn note(&mut self, place: &str, at: Instant, changes: u64) {
        self.read.retain(|_, (when, _)| at.saturating_duration_since(*when) < STANDS_FOR);
        self.read.insert(place.to_string(), (at, changes));
    }

    /// Whether the place's list, read before, still stands at `now` with `changes` asked so far.
    #[must_use]
    pub fn stands(&self, place: &str, now: Instant, changes: u64) -> bool {
        self.read
            .get(place)
            .is_some_and(|(when, asked)| *asked == changes && now.saturating_duration_since(*when) < STANDS_FOR)
    }

    /// Something changed on Proton's side: every list is to be read again.
    pub fn forget(&mut self) {
        self.read.clear();
    }
}

impl Service {
    /// Notes that the list of `place` was just read, asked when `changes` had been asked.
    pub(super) fn list_read(&self, place: &str, changes: u64) {
        self.lists_read.lock().note(place, Instant::now(), changes);
    }

    /// Whether the list of `place` was read a moment ago, with nothing asked since that could have changed it.
    pub(super) fn list_stands(&self, place: &str) -> bool {
        let changes = self.client.changes_asked();
        self.lists_read.lock().stands(place, Instant::now(), changes)
    }
}

#[cfg(test)]
mod tests;
