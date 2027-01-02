//! The key one letter or one file is encrypted with, on its way from one place to another: into a recipient's packet,
//! or, for people outside Proton, into the package itself.

use crate::error::{Error, Result};
use proton_crypto_account::proton_crypto::crypto::{PGPProviderSync, SessionKeyAlgorithm};
use zeroize::Zeroizing;

/// The algorithms Proton's packages have a name for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Algorithm {
    Aes128,
    Aes256,
}

impl Algorithm {
    /// As a package names it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Aes128 => "aes128",
            Self::Aes256 => "aes256",
        }
    }

    const fn to_pgp(self) -> SessionKeyAlgorithm {
        match self {
            Self::Aes128 => SessionKeyAlgorithm::Aes128,
            Self::Aes256 => SessionKeyAlgorithm::Aes256,
        }
    }

    /// Any other is refused: handed on under a wrong name, the key would open nothing for whoever gets it.
    fn of(algorithm: SessionKeyAlgorithm) -> Result<Self> {
        match algorithm {
            SessionKeyAlgorithm::Aes128 => Ok(Self::Aes128),
            SessionKeyAlgorithm::Aes256 => Ok(Self::Aes256),
            SessionKeyAlgorithm::Unknown => Err(Error::other("This file is encrypted in a way that cannot be sent on")),
        }
    }
}

/// Wiped when dropped.
#[derive(Clone)]
pub struct RawSessionKey {
    pub key: Zeroizing<Vec<u8>>,
    pub algorithm: Algorithm,
}

impl RawSessionKey {
    pub(super) fn import<P: PGPProviderSync>(&self, pgp: &P) -> Result<P::SessionKey> {
        pgp.session_key_import(self.key.as_slice(), self.algorithm.to_pgp()).map_err(Error::crypto)
    }

    pub(super) fn export<P: PGPProviderSync>(pgp: &P, key: &P::SessionKey) -> Result<Self> {
        let (bytes, algorithm) = pgp.session_key_export(key).map_err(Error::crypto)?;
        Ok(Self { key: Zeroizing::new(bytes.as_ref().to_vec()), algorithm: Algorithm::of(algorithm)? })
    }
}

#[cfg(test)]
mod tests;
