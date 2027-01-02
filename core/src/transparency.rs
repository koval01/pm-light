//! Key Transparency: proof that Proton shows everyone the same keys of a person.
//!
//! Proton keeps every signed key list in a tree of hashes. A few times a day it takes the tree's root into a
//! certificate from a public authority, which lands in the public Certificate Transparency logs. Whoever is shown a
//! false key is so shown a tree nobody else sees, and that leaves a trace no one can take back.
//!
//! Nothing here touches the network: `service/transparency.rs` asks. The rules are those of Proton's web client.

mod certificate;
pub mod logs;
pub mod name;
mod timestamps;
mod tree;

pub use tree::{Claim, Proof};

use crate::crypto::theirs::Signed;
use logs::Logs;
use proton_crypto_account::keys::SignedKeyList;
use serde::Deserialize;
use sha2::{Digest, Sha256};

/// Proton's key for the places of names in the tree.
const PLACES_KEY: [u8; 32] = [
    0x90, 0xa7, 0x4b, 0x3d, 0x3a, 0xd9, 0xcb, 0x92, 0xe6, 0x2c, 0x4e, 0x9c, 0x32, 0xac, 0xc3, 0xcc, 0x3e, 0xff, 0x19,
    0x9a, 0x32, 0xa0, 0xab, 0x47, 0xa0, 0x58, 0x72, 0xc2, 0xf1, 0x5a, 0x99, 0xc6,
];
const DOMAIN: &str = "keytransparency.ch";
/// The form of the names in the certificates.
const FORM: u8 = 1;

/// Why a proof does not hold. The words are fixed, so they may go into the journal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Fault {
    #[error("a part of it cannot be read")]
    Unreadable,
    #[error("the place in the tree is not that of the name")]
    Place,
    #[error("the proof does not lead to the root of the tree")]
    Root,
    #[error("the root is not in the chain of roots")]
    Chain,
    #[error("the certificate is not from the authority named, or not for this time")]
    Certificate,
    #[error("the certificate is for another root")]
    Name,
    #[error("no public log vouches for the certificate")]
    Logs,
    #[error("the root is too old")]
    Old,
    /// Says nothing of the root: only a newer version of the app could tell.
    #[error("the list of public logs is too old")]
    OldLogs,
    #[error("the keys are not those their owner signed")]
    Keys,
    #[error("the signed list is not whole")]
    List,
}

/// What is known of the keys someone was given for a person.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Everyone is shown these keys.
    Proven,
    /// They are the keys of a signed list so new that no tree has it yet. Proton promises one, and only looking again
    /// later would tell whether it kept its word.
    Recent,
    /// Nothing vouches for them, and the tree confirms it: no list, or an address given up.
    Unproven,
    Failed(Fault),
}

/// What has to be proven of a signed list before the keys beside it count.
#[derive(Clone, Copy, Debug)]
pub enum Needed<'a> {
    /// That there never was one, as the server says.
    Nothing,
    /// That the list stands at `revision`, and that no newer one stands at `next`.
    Place { revision: u32, next: u32, claim: Claim<'a>, then: Verdict },
    /// Nothing can be yet: the list is newer than the trees.
    Later(Verdict),
}

/// An epoch's number, which Proton leaves out or sets to zero where there is none.
fn number(id: Option<u64>) -> Option<u64> {
    id.filter(|id| *id > 0)
}

pub fn needed(signed: &Signed) -> Result<Needed<'_>, Fault> {
    if !signed.agrees {
        return Err(Fault::Keys);
    }
    signed.list.as_ref().map_or(Ok(Needed::Nothing), needed_of)
}

fn needed_of(list: &SignedKeyList) -> Result<Needed<'_>, Fault> {
    let revision = number(Some(list.revision)).and_then(|id| u32::try_from(id).ok()).ok_or(Fault::List)?;
    let next = revision.checked_add(1).ok_or(Fault::List)?;
    let (data, token) = (list.data.as_deref(), list.obsolescence_token.as_deref());
    let Some(since) = number(list.min_epoch_id) else {
        return match (number(list.expected_min_epoch_id), data, token) {
            (Some(_), _, Some(_)) => Ok(Needed::Later(Verdict::Unproven)),
            (Some(_), Some(_), None) => Ok(Needed::Later(Verdict::Recent)),
            _ => Err(Fault::List),
        };
    };
    let since = u32::try_from(since).map_err(|_| Fault::List)?;
    let (claim, then) = match (&list.signature, data, token) {
        (Some(_), Some(list), _) => (Claim::Listed { list, since }, Verdict::Proven),
        (None, _, Some(token)) => (Claim::GivenUp { token, since }, Verdict::Unproven),
        _ => return Err(Fault::List),
    };
    Ok(Needed::Place { revision, next, claim, then })
}

impl Needed<'_> {
    /// `after` is the proof for the list that would come next.
    pub fn prove(&self, root: &Root, name: &str, proof: &Proof, after: Option<&Proof>) -> Result<Verdict, Fault> {
        self.prove_by(&PLACES_KEY, root, name, proof, after)
    }

    fn prove_by(
        &self,
        key: &[u8; 32],
        root: &Root,
        name: &str,
        proof: &Proof,
        after: Option<&Proof>,
    ) -> Result<Verdict, Fault> {
        match *self {
            Self::Nothing => proof.check_never_listed(key, root, name).map(|()| Verdict::Unproven),
            Self::Place { revision, next, claim, then } => {
                proof.check(key, root, name, revision, claim)?;
                after.ok_or(Fault::Unreadable)?.check(key, root, name, next, Claim::Absent)?;
                Ok(then)
            }
            Self::Later(verdict) => Ok(verdict),
        }
    }
}

/// The state of the tree at one time, as Proton gives it.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Epoch {
    #[serde(rename = "EpochID")]
    pub id: u32,
    pub tree_hash: String,
    pub chain_hash: String,
    pub prev_chain_hash: String,
    pub certificate: String,
    pub certificate_issuer: u8,
    pub certificate_time: u64,
}

/// The root of a tree that everyone can see. Only `Epoch::check` makes one, so no proof is held against another.
#[derive(Clone, Copy, Debug)]
pub struct Root {
    hash: [u8; 32],
    /// When its certificate was issued, in seconds since 1970.
    pub issued: u64,
}

impl Epoch {
    /// `now` is in seconds since 1970.
    pub fn check(&self, now: u64, logs: &Logs) -> Result<Root, Fault> {
        if !logs.is_fresh(now) {
            return Err(Fault::OldLogs);
        }
        let read = |text: &str| from_hex::<32>(text).ok_or(Fault::Unreadable);
        let (hash, before, chain) = (read(&self.tree_hash)?, read(&self.prev_chain_hash)?, read(&self.chain_hash)?);
        if sha256(&[&before, &hash]) != chain {
            return Err(Fault::Chain);
        }
        let (first, second) = chain.split_at(16);
        let (first, second) = (crate::hex(first), crate::hex(second));
        let name = format!("{first}.{second}.{}.{}.{FORM}.{DOMAIN}", self.certificate_time, self.id);
        let issued = certificate::check(&self.certificate, self.certificate_issuer, &name, now, logs)?;
        Ok(Root { hash, issued })
    }
}

fn sha256(parts: &[&[u8]]) -> [u8; 32] {
    parts.iter().fold(Sha256::new(), Digest::chain_update).finalize().into()
}

/// Exactly `N` bytes written as hexadecimal, or nothing.
pub(crate) fn from_hex<const N: usize>(text: &str) -> Option<[u8; N]> {
    if text.len() != N * 2 {
        return None;
    }
    let digit = |byte: u8| char::from(byte).to_digit(16);
    let bytes = text.as_bytes().chunks(2).map(|pair| match pair {
        [high, low] => u8::try_from(digit(*high)? * 16 + digit(*low)?).ok(),
        _ => None,
    });
    bytes.collect::<Option<Vec<u8>>>()?.try_into().ok()
}

/// What Proton's server could send: an epoch, a proof, and the body of a certificate.
#[cfg(feature = "fuzzing")]
pub fn read_for_fuzzing(bytes: &[u8]) {
    let now = 1_800_000_000;
    if let Ok(epoch) = serde_json::from_slice::<Epoch>(bytes) {
        let _ = epoch.check(now, Logs::built_in());
        let _ = certificate::check(&epoch.certificate, epoch.certificate_issuer, DOMAIN, now, Logs::built_in());
    }
    if let Ok(proof) = serde_json::from_slice::<Proof>(bytes) {
        let root = Root { hash: [0; 32], issued: now };
        let _ = proof.check(&PLACES_KEY, &root, "someone", 1, Claim::Listed { list: "[]", since: 1 });
        let _ = proof.check_never_listed(&PLACES_KEY, &root, "someone");
        tree::read_for_fuzzing(&proof);
    }
    if let Ok(list) = serde_json::from_slice(bytes) {
        let _ = needed_of(&list);
    }
    if let Ok(text) = std::str::from_utf8(bytes) {
        let _ = (name::of_address(text), name::of_domain(text));
    }
    timestamps::read_for_fuzzing(bytes);
}

#[cfg(test)]
pub(crate) mod tests;
