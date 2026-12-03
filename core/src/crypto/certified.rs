//! The arithmetic of signatures made with X.509 certificates: RSA and ECDSA over SHA-2. Callers pass the certificate's
//! public key as DER and get a yes or a no; the key objects never leave this file.
//!
//! What is weak is refused rather than checked: SHA-1, RSA under 2048 bits. A signature the app cannot check is never
//! called good.

use p256::ecdsa::signature::hazmat::PrehashVerifier as _;
use rsa::{Pkcs1v15Sign, Pss, RsaPublicKey, pkcs8::DecodePublicKey as _, traits::PublicKeyParts as _};
use sha2_for_signatures::{Digest as _, Sha256, Sha384, Sha512};

/// RSA keys shorter than this are refused: 1024 bits have been within reach for years.
const SHORTEST_RSA: usize = 2048;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hash {
    Sha256,
    Sha384,
    Sha512,
}

impl Hash {
    #[must_use]
    pub fn digest(self, data: &[u8]) -> Vec<u8> {
        match self {
            Self::Sha256 => Sha256::digest(data).to_vec(),
            Self::Sha384 => Sha384::digest(data).to_vec(),
            Self::Sha512 => Sha512::digest(data).to_vec(),
        }
    }

    #[must_use]
    pub const fn length(self) -> usize {
        match self {
            Self::Sha256 => 32,
            Self::Sha384 => 48,
            Self::Sha512 => 64,
        }
    }
}

/// How a signature was made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scheme {
    RsaPkcs1(Hash),
    /// RSA-PSS with MGF1 over the same hash, and the salt length the signer named.
    RsaPss(Hash, usize),
    Ecdsa(Hash),
}

/// Why a signature was not checked, as opposed to checked and found false.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// The key is not one of the kinds this file knows, or does not read.
    UnknownKey,
    /// An RSA key too short to mean anything.
    WeakKey,
}

/// Whether `signature` was made over `signed` by the key in `public_key` (a `SubjectPublicKeyInfo`, as DER).
///
/// # Errors
/// When the key is of a kind not checked here, or too weak to be worth checking.
pub fn verify(public_key: &[u8], scheme: Scheme, signed: &[u8], signature: &[u8]) -> Result<bool, Refused> {
    match scheme {
        Scheme::RsaPkcs1(hash) => {
            let key = rsa_key(public_key)?;
            let hashed = hash.digest(signed);
            let padding = match hash {
                Hash::Sha256 => Pkcs1v15Sign::new::<Sha256>(),
                Hash::Sha384 => Pkcs1v15Sign::new::<Sha384>(),
                Hash::Sha512 => Pkcs1v15Sign::new::<Sha512>(),
            };
            Ok(key.verify(padding, &hashed, signature).is_ok())
        }
        Scheme::RsaPss(hash, salt) => {
            let key = rsa_key(public_key)?;
            let hashed = hash.digest(signed);
            let padding = match hash {
                Hash::Sha256 => Pss::new_with_salt::<Sha256>(salt),
                Hash::Sha384 => Pss::new_with_salt::<Sha384>(salt),
                Hash::Sha512 => Pss::new_with_salt::<Sha512>(salt),
            };
            Ok(key.verify(padding, &hashed, signature).is_ok())
        }
        Scheme::Ecdsa(hash) => ecdsa(public_key, &hash.digest(signed), signature),
    }
}

fn rsa_key(public_key: &[u8]) -> Result<RsaPublicKey, Refused> {
    // The crate refuses keys over 4096 bits, which keeps a hostile key from costing much.
    let key = RsaPublicKey::from_public_key_der(public_key).map_err(|_| Refused::UnknownKey)?;
    if key.size() * 8 < SHORTEST_RSA { Err(Refused::WeakKey) } else { Ok(key) }
}

fn ecdsa(public_key: &[u8], hashed: &[u8], signature: &[u8]) -> Result<bool, Refused> {
    if let Ok(key) = p256::ecdsa::VerifyingKey::from_public_key_der(public_key) {
        let Ok(signature) = p256::ecdsa::Signature::from_der(signature) else { return Ok(false) };
        return Ok(key.verify_prehash(hashed, &signature).is_ok());
    }
    if let Ok(key) = p384::ecdsa::VerifyingKey::from_public_key_der(public_key) {
        let Ok(signature) = p384::ecdsa::Signature::from_der(signature) else { return Ok(false) };
        return Ok(key.verify_prehash(hashed, &signature).is_ok());
    }
    Err(Refused::UnknownKey)
}

/// The size of an RSA key in bits, or the curve of an EC key, as the page names it.
#[must_use]
pub fn key_kind(public_key: &[u8]) -> Option<String> {
    if let Ok(key) = RsaPublicKey::from_public_key_der(public_key) {
        return Some(format!("RSA {}", key.size() * 8));
    }
    if p256::ecdsa::VerifyingKey::from_public_key_der(public_key).is_ok() {
        return Some("ECDSA P-256".to_string());
    }
    p384::ecdsa::VerifyingKey::from_public_key_der(public_key).is_ok().then(|| "ECDSA P-384".to_string())
}

#[cfg(test)]
mod tests;
