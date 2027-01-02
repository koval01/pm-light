//! What the tree says of one name: that it holds this list of keys, or none.
//!
//! A leaf's way down is the first 28 bytes of the name's place and the number of the list, so the lists of a name lie
//! side by side, one after another.

use super::{Fault, Root, from_hex, sha256};
use crate::crypto::vrf;
use serde::Deserialize;

/// One step for each bit of the way.
const STEPS: usize = 256;
/// Below these steps lie the lists of one name alone.
const TO_THE_NAME: usize = 224;
const EMPTY: [u8; 32] = [0; 32];

/// Proton's proof about one name and one list, with the hash beside each step down from the root.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Proof {
    pub neighbors: Vec<Option<String>>,
    pub verifier: String,
}

/// What is to be proven of a list. `since` is the epoch the list came with.
#[derive(Clone, Copy, Debug)]
pub enum Claim<'a> {
    Absent,
    /// The text of the list, as it was signed.
    Listed {
        list: &'a str,
        since: u32,
    },
    /// The address was given up, and a token took the place of its list.
    GivenUp {
        token: &'a str,
        since: u32,
    },
}

impl Claim<'_> {
    /// The first epoch whose tree can show it.
    #[must_use]
    pub const fn since(&self) -> u32 {
        match *self {
            Self::Absent => 0,
            Self::Listed { since, .. } | Self::GivenUp { since, .. } => since,
        }
    }
}

impl Proof {
    /// That no list of this name was ever there.
    pub fn check_never_listed(&self, key: &[u8; 32], root: &Root, name: &str) -> Result<(), Fault> {
        self.check(key, root, name, 0, Claim::Absent)?;
        self.no_list_beside()
    }

    fn no_list_beside(&self) -> Result<(), Fault> {
        if self.neighbors.iter().skip(TO_THE_NAME).any(Option::is_some) { Err(Fault::Root) } else { Ok(()) }
    }

    /// `key` is the one the places of names are made with, `name` is as Proton writes it in the tree, and `revision` is
    /// the number of the list.
    pub fn check(&self, key: &[u8; 32], root: &Root, name: &str, revision: u32, claim: Claim<'_>) -> Result<(), Fault> {
        let proof = from_hex(&self.verifier).ok_or(Fault::Unreadable)?;
        let place = vrf::place(key, name.as_bytes(), &proof).ok_or(Fault::Place)?;
        let way = way(&place, revision).ok_or(Fault::Unreadable)?;
        let leaf = match claim {
            Claim::Absent => None,
            Claim::Listed { list, since } => Some(leaf(list, since)),
            // Or a list could be passed off as a token.
            Claim::GivenUp { token, .. } if token.is_empty() || !token.bytes().all(is_hex) => {
                return Err(Fault::Unreadable);
            }
            Claim::GivenUp { token, since } => Some(leaf(token, since)),
        };
        if climb(&self.neighbors, &way, leaf)? == root.hash { Ok(()) } else { Err(Fault::Root) }
    }
}

const fn is_hex(byte: u8) -> bool {
    matches!(byte, b'0'..=b'9' | b'a'..=b'f')
}

/// Proton's web client shifts the second byte of the number by 18 and not by 16, which is the same up to 65535 lists.
fn way(place: &[u8; 64], revision: u32) -> Option<[u8; 32]> {
    [place.first_chunk::<28>()?.as_slice(), &revision.to_be_bytes()].concat().try_into().ok()
}

fn leaf(content: &str, since: u32) -> [u8; 32] {
    sha256(&[&sha256(&[content.as_bytes()]), &since.to_be_bytes()])
}

/// The root that this leaf and its neighbours make. Without a leaf the way ends where the tree does: at an empty place
/// beside the lowest neighbour there is.
fn climb(neighbors: &[Option<String>], way: &[u8; 32], leaf: Option<[u8; 32]>) -> Result<[u8; 32], Fault> {
    if neighbors.len() != STEPS {
        return Err(Fault::Unreadable);
    }
    let to_the_right = way.iter().flat_map(|byte| (0..8).rev().map(move |bit| (byte >> bit) & 1 == 1));
    let steps: Vec<_> = neighbors.iter().zip(to_the_right).collect();
    let below_the_tree = |step: &&(&Option<String>, bool)| leaf.is_none() && step.0.is_none();
    steps.iter().rev().skip_while(below_the_tree).try_fold(leaf.unwrap_or(EMPTY), |hash, (neighbor, right)| {
        let beside = match neighbor {
            Some(text) => from_hex(text).ok_or(Fault::Unreadable)?,
            None => EMPTY,
        };
        Ok(if *right { sha256(&[&beside, &hash]) } else { sha256(&[&hash, &beside]) })
    })
}

/// The climb alone: a made-up proof never gets past its place.
#[cfg(feature = "fuzzing")]
pub fn read_for_fuzzing(proof: &Proof) {
    let _ = climb(&proof.neighbors, &EMPTY, None);
}

#[cfg(test)]
mod tests;
