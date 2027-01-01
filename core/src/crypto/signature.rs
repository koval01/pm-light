//! What a mail's signature says, read from what the verifier reports.

use super::{CLOCK_SKEW_SECONDS, seconds_now};
use proton_crypto_account::proton_crypto::crypto::{
    DataEncoding, PGPProviderSync, UnixTimestamp, VerificationError, Verifier, VerifierSync,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SignatureStatus {
    Valid,
    Invalid,
    Unknown,
    Unsigned,
}

/// With `senders_known`, a signature none of the sender's keys made is not theirs, as Proton's web client has it; with
/// no key of theirs to check it by, it is only unknown.
pub(super) const fn status_of(
    result: &std::result::Result<(), VerificationError>,
    senders_known: bool,
) -> SignatureStatus {
    match result {
        Ok(()) => SignatureStatus::Valid,
        Err(VerificationError::NotSigned(_)) => SignatureStatus::Unsigned,
        Err(VerificationError::Failed(..) | VerificationError::BadContext(..)) => SignatureStatus::Invalid,
        Err(VerificationError::NoVerifier(_)) if senders_known => SignatureStatus::Invalid,
        // Each named, so that one the crate adds is looked at before this compiles again.
        Err(VerificationError::NoVerifier(_) | VerificationError::RuntimeError(_)) => SignatureStatus::Unknown,
    }
}

/// The same for a file with a signature beside it, which a forwarded one may still carry from whoever made it: a key that
/// is not the sender's leaves it unknown.
pub(super) const fn status_of_file(
    result: &std::result::Result<(), VerificationError>,
    senders_known: bool,
) -> SignatureStatus {
    if !senders_known {
        return SignatureStatus::Unknown;
    }
    match result {
        Ok(()) => SignatureStatus::Valid,
        Err(VerificationError::NoVerifier(_)) => SignatureStatus::Unknown,
        // There is a signature, and one that cannot be read is no better than one that does not fit.
        Err(
            VerificationError::NotSigned(_)
            | VerificationError::Failed(..)
            | VerificationError::BadContext(..)
            | VerificationError::RuntimeError(_),
        ) => SignatureStatus::Invalid,
    }
}

/// Whether one of `sender_keys` made the armored `signature` over `data`, and whether any of those keys could be read.
pub(super) fn detached<P: PGPProviderSync>(
    pgp: &P,
    data: &[u8],
    signature: &[u8],
    sender_keys: &[String],
) -> (Result<(), VerificationError>, bool) {
    let senders = super::theirs::readable(pgp, sender_keys);
    let checked = pgp
        .new_verifier()
        .with_verification_keys(&senders)
        .at_verification_time(UnixTimestamp::new(seconds_now() + CLOCK_SKEW_SECONDS))
        .verify_detached(data, signature, DataEncoding::Armor)
        .map(drop);
    (checked, !senders.is_empty())
}

/// For the fuzzer (fuzz/): packets without armor, as a message, a key and a signature. A message is read by the same
/// code once it is decrypted, and anyone who has a person's public key can encrypt any packets to them.
#[cfg(feature = "fuzzing")]
pub fn read_for_fuzzing(packets: &[u8]) {
    let pgp = super::new_pgp_provider();
    let senders: Vec<_> = pgp.public_key_import(packets, DataEncoding::Bytes).into_iter().collect();
    let verifier = || pgp.new_verifier().with_verification_keys(&senders);
    let _ = verifier().verify_inline(packets, DataEncoding::Bytes);
    let _ = verifier().verify_detached(packets, packets, DataEncoding::Bytes);
}
