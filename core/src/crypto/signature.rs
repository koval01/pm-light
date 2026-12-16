//! What a mail's signature says, read from what the verifier reports.

use proton_crypto_account::proton_crypto::crypto::VerificationError;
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
        Err(_) => SignatureStatus::Unknown,
    }
}
