//! The algorithms a signed file names, turned into what `crypto::certified` checks. What is weak or unknown here is
//! never checked, and never good.

use super::Unsupported;
use crate::crypto::certified::{Hash, Scheme};
use der::{Decode as _, Encode as _, asn1::ObjectIdentifier as Oid};
use rsa::pkcs1::RsaPssParams;
use x509_cert::spki::AlgorithmIdentifierOwned;

const SHA256: Oid = Oid::new_unwrap("2.16.840.1.101.3.4.2.1");
const SHA384: Oid = Oid::new_unwrap("2.16.840.1.101.3.4.2.2");
const SHA512: Oid = Oid::new_unwrap("2.16.840.1.101.3.4.2.3");
const SHA1: Oid = Oid::new_unwrap("1.3.14.3.2.26");
const MD5: Oid = Oid::new_unwrap("1.2.840.113549.2.5");

const RSA: Oid = Oid::new_unwrap("1.2.840.113549.1.1.1");
const RSA_PSS: Oid = Oid::new_unwrap("1.2.840.113549.1.1.10");
const MGF1: Oid = Oid::new_unwrap("1.2.840.113549.1.1.8");
const SHA256_WITH_RSA: Oid = Oid::new_unwrap("1.2.840.113549.1.1.11");
const SHA384_WITH_RSA: Oid = Oid::new_unwrap("1.2.840.113549.1.1.12");
const SHA512_WITH_RSA: Oid = Oid::new_unwrap("1.2.840.113549.1.1.13");
const SHA1_WITH_RSA: Oid = Oid::new_unwrap("1.2.840.113549.1.1.5");
const MD5_WITH_RSA: Oid = Oid::new_unwrap("1.2.840.113549.1.1.4");
const EC_PUBLIC_KEY: Oid = Oid::new_unwrap("1.2.840.10045.2.1");
const ECDSA_WITH_SHA256: Oid = Oid::new_unwrap("1.2.840.10045.4.3.2");
const ECDSA_WITH_SHA384: Oid = Oid::new_unwrap("1.2.840.10045.4.3.3");
const ECDSA_WITH_SHA512: Oid = Oid::new_unwrap("1.2.840.10045.4.3.4");
const ECDSA_WITH_SHA1: Oid = Oid::new_unwrap("1.2.840.10045.4.1");

/// The hash a digest algorithm names.
///
/// # Errors
/// SHA-1 and MD5 as weak, anything else as unknown.
pub const fn digest(algorithm: &AlgorithmIdentifierOwned) -> Result<Hash, Unsupported> {
    hash(algorithm.oid)
}

const fn hash(oid: Oid) -> Result<Hash, Unsupported> {
    match oid {
        SHA256 => Ok(Hash::Sha256),
        SHA384 => Ok(Hash::Sha384),
        SHA512 => Ok(Hash::Sha512),
        SHA1 | MD5 => Err(Unsupported::WeakHash),
        _ => Err(Unsupported::Algorithm),
    }
}

/// How a signer's signature was made. A bare key algorithm (`rsaEncryption`, `id-ecPublicKey`) takes the hash of
/// the digest the signer named, as RFC 5652 and RFC 5753 have it.
///
/// # Errors
/// When the algorithm is weak or not one checked here.
pub fn signer_scheme(algorithm: &AlgorithmIdentifierOwned, digest: Hash) -> Result<Scheme, Unsupported> {
    match algorithm.oid {
        RSA => Ok(Scheme::RsaPkcs1(digest)),
        EC_PUBLIC_KEY => Ok(Scheme::Ecdsa(digest)),
        _ => named_scheme(algorithm),
    }
}

/// How a certificate's issuer signed it, when that is something checked here.
#[must_use]
pub fn certificate_scheme(algorithm: &AlgorithmIdentifierOwned) -> Option<Scheme> {
    named_scheme(algorithm).ok()
}

fn named_scheme(algorithm: &AlgorithmIdentifierOwned) -> Result<Scheme, Unsupported> {
    match algorithm.oid {
        SHA256_WITH_RSA => Ok(Scheme::RsaPkcs1(Hash::Sha256)),
        SHA384_WITH_RSA => Ok(Scheme::RsaPkcs1(Hash::Sha384)),
        SHA512_WITH_RSA => Ok(Scheme::RsaPkcs1(Hash::Sha512)),
        ECDSA_WITH_SHA256 => Ok(Scheme::Ecdsa(Hash::Sha256)),
        ECDSA_WITH_SHA384 => Ok(Scheme::Ecdsa(Hash::Sha384)),
        ECDSA_WITH_SHA512 => Ok(Scheme::Ecdsa(Hash::Sha512)),
        RSA_PSS => pss(algorithm),
        SHA1_WITH_RSA | MD5_WITH_RSA | ECDSA_WITH_SHA1 => Err(Unsupported::WeakHash),
        _ => Err(Unsupported::Algorithm),
    }
}

/// RSA-PSS with its parameters: a hash, MGF1 over the same hash, and a salt length. Left out, the hash is SHA-1.
fn pss(algorithm: &AlgorithmIdentifierOwned) -> Result<Scheme, Unsupported> {
    let parameters = algorithm.parameters.as_ref().ok_or(Unsupported::WeakHash)?;
    let der = parameters.to_der().map_err(|_| Unsupported::Algorithm)?;
    let parameters = RsaPssParams::from_der(&der).map_err(|_| Unsupported::Algorithm)?;
    let hashed = hash(parameters.hash.oid)?;
    let mask = parameters.mask_gen.parameters.ok_or(Unsupported::WeakHash)?;
    if parameters.mask_gen.oid != MGF1 || hash(mask.oid)? != hashed {
        return Err(Unsupported::Algorithm);
    }
    Ok(Scheme::RsaPss(hashed, usize::from(parameters.salt_len)))
}

/// Whether a key of the algorithm `key` could have made a signature of `scheme`.
#[must_use]
pub fn same_family(scheme: Scheme, key: Oid) -> bool {
    match scheme {
        Scheme::RsaPkcs1(_) | Scheme::RsaPss(..) => key == RSA || key == RSA_PSS,
        Scheme::Ecdsa(_) => key == EC_PUBLIC_KEY,
    }
}

#[cfg(test)]
mod tests;
