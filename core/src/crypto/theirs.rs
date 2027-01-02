//! Somebody else's keys, as Proton's server names them.
//!
//! Which of them count is settled by Proton's own crate, by the rules of its web client. What it leaves open is settled
//! here, and always against sending in the clear.

use super::new_pgp_provider;
use crate::{
    error::{Error, Result},
    send::{PublicKeyRow, encryption_is_off},
};
use proton_crypto_account::{
    keys::{
        APIPublicAddressKeyGroup, APIPublicKey, AddressType, PublicAddressKey, PublicAddressKeyGroup,
        PublicAddressKeys, RecipientType, SKLKeyData, SignedKeyList,
    },
    proton_crypto::crypto::{DataEncoding, PGPProviderSync, PublicKey},
};

/// The answer of `GET /core/v4/keys/all`.
pub use proton_crypto_account::keys::APIPublicAddressKeys as AllKeys;

/// Far more than anyone has. Reading a key costs time, and the server chooses how many it sends.
const MOST_KEYS: usize = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    Encrypting,
    /// Someone who turned encryption off still signs their mail.
    Verifying,
}

/// Who someone is to the sender of a letter.
#[derive(Clone, Debug)]
pub enum Theirs {
    /// Someone at Proton. With no keys here none could be used, and nothing may go to them in the clear.
    Inside(Vec<PublicKeyRow>),
    /// Someone at Proton who turned encryption off themselves.
    EncryptionOff,
    /// Someone elsewhere, who gets ordinary mail.
    Outside,
}

/// A list of keys signed by their owner, to be held against Proton's tree (`transparency.rs`).
#[derive(Clone, Debug, Default)]
pub struct Signed {
    /// The list of a whole domain, and not of one address.
    pub of_domain: bool,
    /// Whether the keys that are used come from beside this list.
    pub counts: bool,
    /// Whether the keys beside it are those it names.
    pub agrees: bool,
    pub list: Option<SignedKeyList>,
}

pub(super) fn readable<P: PGPProviderSync>(pgp: &P, armored: &[String]) -> Vec<P::PublicKey> {
    armored.iter().filter_map(|key| pgp.public_key_import(key, DataEncoding::Armor).ok()).collect()
}

pub fn their_keys(mut answer: AllKeys, purpose: Purpose) -> Result<Theirs> {
    let pgp = new_pgp_provider();
    let some_unreadable = leave_out_unreadable(&pgp, &mut answer)?;
    let turned_off = encryption_is_off(&answer.address_keys.keys.iter().map(row_of).collect::<Vec<_>>());
    let at_proton = answer.proton_mx;

    let keys = answer.import(&pgp).map_err(Error::crypto)?;
    log::info!("the keys of a person are those of the list signed for them: {}", as_signed(&keys));

    let chosen = keys.into_inbox_keys(purpose == Purpose::Verifying);
    if chosen.recipient_type == RecipientType::Internal {
        let rows = chosen.public_keys.iter().map(|key| {
            let armored = pgp.public_key_export(&key.public_keys, DataEncoding::Armor).map_err(Error::crypto)?;
            let public_key = String::from_utf8(armored.as_ref().to_vec()).map_err(Error::crypto)?;
            Ok(PublicKeyRow { flags: key.flags.to_u32(), public_key })
        });
        return Ok(Theirs::Inside(rows.collect::<Result<_>>()?));
    }
    // A key that could not be read may be the very one the letter should have been encrypted to.
    Ok(if some_unreadable {
        Theirs::Inside(Vec::new())
    } else if chosen.is_internal_with_disabled_e2ee && turned_off {
        Theirs::EncryptionOff
    } else if at_proton {
        Theirs::Inside(Vec::new())
    } else {
        Theirs::Outside
    })
}

/// The lists that stand behind someone's keys. An address without keys has to be proven to have none, and so has its
/// domain: a key beside neither list is only as good as the server's word.
///
/// An error when a key that cannot be read here leaves open whether the keys are those of the list.
pub fn signed_lists(mut answer: AllKeys) -> Result<Vec<Signed>> {
    let pgp = new_pgp_provider();
    let of_address = answer.address_keys.keys.len();
    let of_domain = answer.catch_all_keys.as_ref().map_or(0, |group| group.keys.len());
    leave_out_unreadable(&pgp, &mut answer)?;
    let keys = answer.import(&pgp).map_err(Error::crypto)?;
    let address = signed(&keys.address, of_address)?;
    let domain = keys.catch_all.as_ref().map(|group| signed(group, of_domain));
    let no_keys = keys.address.keys.is_empty();
    let prints: Vec<_> = keys.address.keys.iter().map(print_and_flags).collect();

    // The same list stands behind the keys for a letter and for a signature, whichever of its keys are taken.
    let chosen = keys.into_inbox_keys(false);
    let from_address = chosen.is_internal_with_disabled_e2ee
        || chosen.public_keys.first().is_some_and(|key| prints.contains(&print_and_flags(key)));
    let mut lists = vec![Signed { counts: from_address, ..address }];
    if !from_address && (no_keys || domain.is_some()) {
        let domain = domain.unwrap_or_else(|| Ok(Signed { agrees: true, ..Signed::default() }))?;
        lists.push(Signed { of_domain: true, counts: chosen.address_type == AddressType::CatchAll, ..domain });
    }
    Ok(lists)
}

/// Keys without a list are for the tree to judge, which then has to have none for them either. `named` is how many keys
/// there were before those that cannot be read were left out.
fn signed<K: PublicKey>(group: &PublicAddressKeyGroup<K>, named: usize) -> Result<Signed> {
    let list = group.signed_key_list.clone();
    let names_keys = list.as_ref().is_some_and(|list| list.data.is_some());
    let agrees = !names_keys || (!group.keys.is_empty() && agrees(group));
    // The key left out may be the very one missing. A key the list does not have is false whatever else is there.
    if !agrees && group.keys.len() < named && all_listed(group) {
        return Err(Error::other("A key of the signed list cannot be read here"));
    }
    Ok(Signed { agrees, list, ..Signed::default() })
}

/// Whether the list has each of these keys, whatever else it has.
fn all_listed<K: PublicKey>(group: &PublicAddressKeyGroup<K>) -> bool {
    let listed = group.signed_key_list.as_ref().and_then(|list| list.signed_key_list_data().ok());
    listed.is_some_and(|listed| group.keys.iter().all(|key| listed.0.contains(&as_listed(key))))
}

fn print_and_flags<K: PublicKey>(key: &PublicAddressKey<K>) -> (String, u32) {
    (key.public_keys.key_fingerprint().to_string(), key.flags.to_u32())
}

/// Proton's crate gives up over one key it cannot read, where its web client leaves out that key alone. Answers
/// whether there was one.
fn leave_out_unreadable<P: PGPProviderSync>(pgp: &P, answer: &mut AllKeys) -> Result<bool> {
    let named = count(answer);
    if named > MOST_KEYS {
        return Err(Error::other("Proton named too many keys for one person"));
    }
    for keys in groups(answer) {
        keys.retain(|key| pgp.public_key_import(&key.public_key, DataEncoding::Armor).is_ok());
    }
    Ok(count(answer) < named)
}

fn row_of(key: &APIPublicKey) -> PublicKeyRow {
    PublicKeyRow { flags: key.flags.to_u32(), public_key: key.public_key.clone() }
}

fn groups(answer: &mut AllKeys) -> impl Iterator<Item = &mut Vec<APIPublicKey>> {
    let catch_all = answer.catch_all_keys.as_mut().map(|group| &mut group.keys);
    let unverified = answer.unverified_keys.as_mut().map(|group| &mut group.keys);
    std::iter::once(&mut answer.address_keys.keys).chain(catch_all).chain(unverified)
}

fn count(answer: &AllKeys) -> usize {
    let of = |group: &APIPublicAddressKeyGroup| group.keys.len();
    of(&answer.address_keys)
        + answer.catch_all_keys.as_ref().map_or(0, of)
        + answer.unverified_keys.as_ref().map_or(0, |group| group.keys.len())
}

fn as_signed<K: PublicKey>(keys: &PublicAddressKeys<K>) -> bool {
    agrees(&keys.address) && keys.catch_all.as_ref().is_none_or(agrees)
}

/// Whether the keys are exactly those of the list their owner signed: the same prints, flags and primary key, in any
/// order. An address given up has a list that names none.
fn agrees<K: PublicKey>(group: &PublicAddressKeyGroup<K>) -> bool {
    let Some(list) = group.signed_key_list.as_ref().filter(|list| list.data.is_some()) else {
        return group.keys.is_empty();
    };
    let given = group.keys.iter().map(as_listed);
    // Counted before they are put in order: the list is as long as the server likes.
    list.signed_key_list_data()
        .is_ok_and(|listed| listed.0.len() == group.keys.len() && in_order(listed.0) == in_order(given.collect()))
}

fn as_listed<K: PublicKey>(key: &PublicAddressKey<K>) -> SKLKeyData {
    SKLKeyData {
        primary: key.primary,
        flags: key.flags,
        fingerprint: key.public_keys.key_fingerprint(),
        sha265_fingerprints: key.public_keys.sha256_key_fingerprints(),
    }
}

fn in_order(mut keys: Vec<SKLKeyData>) -> Vec<SKLKeyData> {
    keys.sort_by_cached_key(|key| (key.fingerprint.to_string(), key.flags.to_u32(), key.primary));
    keys
}

#[cfg(test)]
pub(crate) mod tests;
