//! The slots of the accounts, and the list of them kept between starts.

use crate::error::Result;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// The slot of the only account there was before there could be several: what it kept is found where it was.
pub const FIRST: &str = "first";
const SLOT_BYTES: usize = 8;

/// The slots as they are kept between starts. Nothing in it is private.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct Known {
    pub open: String,
    /// In the order they were last on screen, the latest at the end.
    #[serde(default)]
    pub beside: Vec<String>,
    /// Those the person keeps at the top of the list, in their own order.
    #[serde(default)]
    pub pinned: Vec<String>,
}

impl Default for Known {
    fn default() -> Self {
        Self { open: FIRST.to_string(), beside: Vec::new(), pinned: Vec::new() }
    }
}

impl Known {
    /// A slot becomes the name of a folder and of an entry in the secret store, so one that was not made here is
    /// passed over, wherever it was read from.
    pub(super) fn checked(self) -> Self {
        let mut seen = HashSet::new();
        let mut slots = std::iter::once(self.open).chain(self.beside);
        let mut slots = slots.by_ref().filter(|slot| is_slot(slot) && seen.insert(slot.clone()));
        let Some(open) = slots.next() else { return Self::default() };
        let beside: Vec<String> = slots.collect();
        // Each slot is taken out as its pin is read, so a second pin of it is passed over.
        let pinned = self.pinned.into_iter().filter(|slot| seen.remove(slot)).collect();
        Self { open, beside, pinned }
    }
}

/// What a slot's own entry or folder is called, beside the one there was before there could be several.
#[must_use]
pub fn name_for(slot: &str, first: &str) -> String {
    if slot == FIRST { first.to_string() } else { format!("{first}-{slot}") }
}

pub(super) fn is_slot(slot: &str) -> bool {
    let made_here = |b: u8| b.is_ascii_digit() || (b'a'..=b'f').contains(&b);
    slot == FIRST || (slot.len() == SLOT_BYTES * 2 && slot.bytes().all(made_here))
}

/// Where the slots are kept between starts.
pub trait Keeper: Send + Sync {
    /// `None` when nothing is kept yet. An error when it could not be read: what is there is then left alone.
    fn load(&self) -> Result<Option<Known>>;
    fn save(&self, known: &Known);
}

pub(super) fn new_slot() -> String {
    crate::hex(&rand::random::<[u8; SLOT_BYTES]>())
}
