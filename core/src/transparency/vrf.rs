//! Where a name stands in the tree, proven without telling the other names: ECVRF-EDWARDS25519-SHA512-TAI.
//!
//! Proton's tree is built on draft 10 of the standard (draft-irtf-cfrg-vrf-10), which leaves the public key out of the
//! challenge. The crates there are follow the final RFC 9381, which puts it in, so none can read these proofs. The
//! arithmetic is `curve25519-dalek`'s: only the order of the steps is written here, and checked on the draft's examples.

use curve25519_dalek::{EdwardsPoint, Scalar, edwards::CompressedEdwardsY};
use sha2::{Digest, Sha512};

/// A point, a challenge of 16 bytes and a scalar.
pub const PROOF: usize = 80;

const TO_CURVE: u8 = 1;
const CHALLENGE: u8 = 2;
const OUTPUT: u8 = 3;

/// The place of `name`, if `proof` shows that the holder of `key` worked it out (section 5.3).
pub fn place(key: &[u8; 32], name: &[u8], proof: &[u8; PROOF]) -> Option<[u8; 64]> {
    let (gamma, rest) = proof.split_first_chunk::<32>()?;
    let (challenge, response) = rest.split_first_chunk::<16>()?;
    let gamma = point(*gamma)?;
    let c = Scalar::from_bytes_mod_order(widened(challenge)?);
    let s = Option::<Scalar>::from(Scalar::from_canonical_bytes(response.try_into().ok()?))?;

    let h = to_curve(key, name)?;
    let u = EdwardsPoint::mul_base(&s) - point(*key)? * c;
    let v = h * s - gamma * c;
    let points = [h, gamma, u, v].map(|point| point.compress().to_bytes());
    let expected = hashed(CHALLENGE, &points.each_ref().map(<[u8; 32]>::as_slice));
    if !expected.starts_with(challenge) {
        return None;
    }
    Some(hashed(OUTPUT, &[gamma.mul_by_cofactor().compress().as_bytes()]))
}

/// Section 5.4.1.1: tries one counter after another until the hash is a point.
fn to_curve(key: &[u8; 32], name: &[u8]) -> Option<EdwardsPoint> {
    (0..=u8::MAX).find_map(|counter| {
        let hash = hashed(TO_CURVE, &[key, name, &[counter]]);
        Some(point(*hash.first_chunk::<32>()?)?.mul_by_cofactor())
    })
}

fn point(bytes: [u8; 32]) -> Option<EdwardsPoint> {
    CompressedEdwardsY(bytes).decompress_rfc8032()
}

fn widened(challenge: &[u8; 16]) -> Option<[u8; 32]> {
    [challenge.as_slice(), &[0; 16]].concat().try_into().ok()
}

/// Every hash of the suite begins with its number, 3, and the step's, and ends with a zero.
fn hashed(step: u8, parts: &[&[u8]]) -> [u8; 64] {
    let start = Sha512::new().chain_update([3, step]);
    parts.iter().fold(start, |hash, part| hash.chain_update(part)).chain_update([0]).finalize().into()
}

#[cfg(test)]
pub mod tests;
