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

pub(super) const fn status_of(result: &std::result::Result<(), VerificationError>) -> SignatureStatus {
    match result {
        Ok(()) => SignatureStatus::Valid,
        Err(VerificationError::NotSigned(_)) => SignatureStatus::Unsigned,
        Err(VerificationError::Failed(..) | VerificationError::BadContext(..)) => SignatureStatus::Invalid,
        Err(_) => SignatureStatus::Unknown,
    }
}
