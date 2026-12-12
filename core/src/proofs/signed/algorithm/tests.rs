use super::{Unsupported, certificate_scheme, digest, same_family, signer_scheme};
use crate::crypto::certified::{Hash, Scheme};
use der::{Any, Decode as _, Encode as _, asn1::ObjectIdentifier as Oid};
use rsa::pkcs1::RsaPssParams;
use x509_cert::spki::{AlgorithmIdentifierOwned, AlgorithmIdentifierRef};

fn named(oid: &str) -> AlgorithmIdentifierOwned {
    AlgorithmIdentifierOwned { oid: Oid::new_unwrap(oid), parameters: None }
}

#[test]
fn digests_are_known_weak_or_unknown() {
    assert_eq!(digest(&named("2.16.840.1.101.3.4.2.1")), Ok(Hash::Sha256));
    assert_eq!(digest(&named("2.16.840.1.101.3.4.2.2")), Ok(Hash::Sha384));
    assert_eq!(digest(&named("2.16.840.1.101.3.4.2.3")), Ok(Hash::Sha512));
    assert_eq!(digest(&named("1.3.14.3.2.26")), Err(Unsupported::WeakHash));
    assert_eq!(digest(&named("1.2.840.113549.2.5")), Err(Unsupported::WeakHash));
    // SHA-224 and SHA3-256 are not taken.
    assert_eq!(digest(&named("2.16.840.1.101.3.4.2.4")), Err(Unsupported::Algorithm));
    assert_eq!(digest(&named("2.16.840.1.101.3.4.2.8")), Err(Unsupported::Algorithm));
}

#[test]
fn a_bare_key_algorithm_takes_the_signers_digest() {
    assert_eq!(signer_scheme(&named("1.2.840.113549.1.1.1"), Hash::Sha384), Ok(Scheme::RsaPkcs1(Hash::Sha384)));
    assert_eq!(signer_scheme(&named("1.2.840.10045.2.1"), Hash::Sha512), Ok(Scheme::Ecdsa(Hash::Sha512)));
    // A bare key algorithm is not one a certificate is signed with.
    assert_eq!(certificate_scheme(&named("1.2.840.113549.1.1.1")), None);
}

#[test]
fn a_named_algorithm_brings_its_own_hash() {
    let cases = [
        ("1.2.840.113549.1.1.11", Scheme::RsaPkcs1(Hash::Sha256)),
        ("1.2.840.113549.1.1.12", Scheme::RsaPkcs1(Hash::Sha384)),
        ("1.2.840.113549.1.1.13", Scheme::RsaPkcs1(Hash::Sha512)),
        ("1.2.840.10045.4.3.2", Scheme::Ecdsa(Hash::Sha256)),
        ("1.2.840.10045.4.3.3", Scheme::Ecdsa(Hash::Sha384)),
        ("1.2.840.10045.4.3.4", Scheme::Ecdsa(Hash::Sha512)),
    ];
    for (oid, scheme) in cases {
        assert_eq!(signer_scheme(&named(oid), Hash::Sha256), Ok(scheme), "{oid}");
        assert_eq!(signer_scheme(&named(oid), Hash::Sha512), Ok(scheme), "{oid}");
        assert_eq!(certificate_scheme(&named(oid)), Some(scheme), "{oid}");
    }
}

#[test]
fn weak_and_unknown_signature_algorithms_are_refused() {
    for weak in ["1.2.840.113549.1.1.5", "1.2.840.113549.1.1.4", "1.2.840.10045.4.1"] {
        assert_eq!(signer_scheme(&named(weak), Hash::Sha256), Err(Unsupported::WeakHash), "{weak}");
        assert_eq!(certificate_scheme(&named(weak)), None, "{weak}");
    }
    // Ed25519 and DSA.
    for unknown in ["1.3.101.112", "2.16.840.1.101.3.4.3.2"] {
        assert_eq!(signer_scheme(&named(unknown), Hash::Sha256), Err(Unsupported::Algorithm), "{unknown}");
    }
}

fn pss(hash: &str, mask_hash: &str, mask: &str, salt: u8) -> AlgorithmIdentifierOwned {
    let hash = Oid::new_unwrap(hash);
    let mask_hash = Oid::new_unwrap(mask_hash);
    let parameters = RsaPssParams {
        hash: AlgorithmIdentifierRef { oid: hash, parameters: None },
        mask_gen: x509_cert::spki::AlgorithmIdentifier {
            oid: Oid::new_unwrap(mask),
            parameters: Some(AlgorithmIdentifierRef { oid: mask_hash, parameters: None }),
        },
        salt_len: salt,
        trailer_field: rsa::pkcs1::TrailerField::BC,
    };
    AlgorithmIdentifierOwned {
        oid: Oid::new_unwrap("1.2.840.113549.1.1.10"),
        parameters: Some(Any::from_der(&parameters.to_der().unwrap()).unwrap()),
    }
}

const SHA256: &str = "2.16.840.1.101.3.4.2.1";
const SHA512: &str = "2.16.840.1.101.3.4.2.3";
const MGF1: &str = "1.2.840.113549.1.1.8";

#[test]
fn pss_is_read_with_its_parameters() {
    assert_eq!(signer_scheme(&pss(SHA256, SHA256, MGF1, 32), Hash::Sha256), Ok(Scheme::RsaPss(Hash::Sha256, 32)));
    assert_eq!(signer_scheme(&pss(SHA512, SHA512, MGF1, 64), Hash::Sha256), Ok(Scheme::RsaPss(Hash::Sha512, 64)));
    assert_eq!(certificate_scheme(&pss(SHA256, SHA256, MGF1, 20)), Some(Scheme::RsaPss(Hash::Sha256, 20)));
}

#[test]
fn pss_that_is_weak_or_mixed_is_refused() {
    // Without parameters PSS means SHA-1.
    assert_eq!(signer_scheme(&named("1.2.840.113549.1.1.10"), Hash::Sha256), Err(Unsupported::WeakHash));
    assert_eq!(
        signer_scheme(&pss("1.3.14.3.2.26", "1.3.14.3.2.26", MGF1, 20), Hash::Sha256),
        Err(Unsupported::WeakHash)
    );
    assert_eq!(signer_scheme(&pss(SHA256, "1.3.14.3.2.26", MGF1, 32), Hash::Sha256), Err(Unsupported::WeakHash));
    assert_eq!(signer_scheme(&pss(SHA256, SHA512, MGF1, 32), Hash::Sha256), Err(Unsupported::Algorithm));
    assert_eq!(signer_scheme(&pss(SHA256, SHA256, "1.2.3.4", 32), Hash::Sha256), Err(Unsupported::Algorithm));
    let rubbish = AlgorithmIdentifierOwned {
        oid: Oid::new_unwrap("1.2.840.113549.1.1.10"),
        parameters: Some(Any::from_der(&[0x04, 0x01, 0x00]).unwrap()),
    };
    assert_eq!(signer_scheme(&rubbish, Hash::Sha256), Err(Unsupported::Algorithm));
}

#[test]
fn a_key_belongs_to_one_family() {
    let rsa = Oid::new_unwrap("1.2.840.113549.1.1.1");
    let rsa_pss = Oid::new_unwrap("1.2.840.113549.1.1.10");
    let ec = Oid::new_unwrap("1.2.840.10045.2.1");
    let ed25519 = Oid::new_unwrap("1.3.101.112");
    assert!(same_family(Scheme::RsaPkcs1(Hash::Sha256), rsa));
    assert!(same_family(Scheme::RsaPss(Hash::Sha256, 32), rsa));
    assert!(same_family(Scheme::RsaPss(Hash::Sha256, 32), rsa_pss));
    assert!(same_family(Scheme::Ecdsa(Hash::Sha256), ec));
    assert!(!same_family(Scheme::RsaPkcs1(Hash::Sha256), ec));
    assert!(!same_family(Scheme::Ecdsa(Hash::Sha256), rsa));
    assert!(!same_family(Scheme::Ecdsa(Hash::Sha256), ed25519));
    assert!(!same_family(Scheme::RsaPkcs1(Hash::Sha256), ed25519));
}
