use super::{Hash, Refused, Scheme, key_kind, verify};

const LETTER: &[u8] = include_bytes!("../../proofs/signed/fixtures/letter.txt");
const CHANGED: &[u8] = include_bytes!("../../proofs/signed/fixtures/letter-changed.txt");
const RSA: &[u8] = include_bytes!("../../proofs/signed/fixtures/raw/rsa.der");
const EC256: &[u8] = include_bytes!("../../proofs/signed/fixtures/raw/ec256.der");
const EC384: &[u8] = include_bytes!("../../proofs/signed/fixtures/raw/ec384.der");
const WEAK: &[u8] = include_bytes!("../../proofs/signed/fixtures/raw/weak.der");
const ED25519: &[u8] = include_bytes!("../../proofs/signed/fixtures/raw/ed25519.der");

fn signature(name: &str) -> Vec<u8> {
    let path = format!("{}/src/proofs/signed/fixtures/raw/{name}.sig", env!("CARGO_MANIFEST_DIR"));
    std::fs::read(path).unwrap()
}

#[test]
fn rsa_signatures_made_by_openssl_are_good() {
    for (name, hash) in [("rsa-sha256", Hash::Sha256), ("rsa-sha384", Hash::Sha384), ("rsa-sha512", Hash::Sha512)] {
        assert_eq!(verify(RSA, Scheme::RsaPkcs1(hash), LETTER, &signature(name)), Ok(true), "{name}");
    }
}

#[test]
fn rsa_pss_signatures_made_by_openssl_are_good() {
    assert_eq!(verify(RSA, Scheme::RsaPss(Hash::Sha256, 32), LETTER, &signature("rsa-pss-sha256")), Ok(true));
    assert_eq!(verify(RSA, Scheme::RsaPss(Hash::Sha512, 64), LETTER, &signature("rsa-pss-sha512")), Ok(true));
}

#[test]
fn ecdsa_signatures_on_both_curves_are_good() {
    assert_eq!(verify(EC256, Scheme::Ecdsa(Hash::Sha256), LETTER, &signature("ec256-sha256")), Ok(true));
    assert_eq!(verify(EC384, Scheme::Ecdsa(Hash::Sha384), LETTER, &signature("ec384-sha384")), Ok(true));
    // A curve and a hash of different sizes, which CMS allows.
    assert_eq!(verify(EC256, Scheme::Ecdsa(Hash::Sha512), LETTER, &signature("ec256-sha512")), Ok(true));
}

#[test]
fn a_changed_letter_is_not_what_was_signed() {
    let cases = [
        (RSA, Scheme::RsaPkcs1(Hash::Sha256), "rsa-sha256"),
        (RSA, Scheme::RsaPss(Hash::Sha256, 32), "rsa-pss-sha256"),
        (EC256, Scheme::Ecdsa(Hash::Sha256), "ec256-sha256"),
        (EC384, Scheme::Ecdsa(Hash::Sha384), "ec384-sha384"),
    ];
    for (key, scheme, name) in cases {
        assert_eq!(verify(key, scheme, CHANGED, &signature(name)), Ok(false), "{name}");
    }
}

#[test]
fn a_signature_checked_with_the_wrong_hash_is_false() {
    assert_eq!(verify(RSA, Scheme::RsaPkcs1(Hash::Sha384), LETTER, &signature("rsa-sha256")), Ok(false));
    assert_eq!(verify(RSA, Scheme::RsaPss(Hash::Sha512, 32), LETTER, &signature("rsa-pss-sha256")), Ok(false));
    assert_eq!(verify(EC256, Scheme::Ecdsa(Hash::Sha384), LETTER, &signature("ec256-sha256")), Ok(false));
}

#[test]
fn pss_and_pkcs1_are_not_taken_for_each_other() {
    assert_eq!(verify(RSA, Scheme::RsaPss(Hash::Sha256, 32), LETTER, &signature("rsa-sha256")), Ok(false));
    assert_eq!(verify(RSA, Scheme::RsaPkcs1(Hash::Sha256), LETTER, &signature("rsa-pss-sha256")), Ok(false));
}

#[test]
fn a_flipped_bit_anywhere_in_a_signature_breaks_it() {
    for (key, scheme, name) in
        [(RSA, Scheme::RsaPkcs1(Hash::Sha256), "rsa-sha256"), (EC256, Scheme::Ecdsa(Hash::Sha256), "ec256-sha256")]
    {
        let good = signature(name);
        for at in [0, good.len() / 2, good.len() - 1] {
            let mut bad = good.clone();
            bad[at] ^= 1;
            assert_eq!(verify(key, scheme, LETTER, &bad), Ok(false), "{name} at {at}");
        }
    }
}

#[test]
fn another_key_does_not_vouch_for_a_signature() {
    assert_eq!(verify(EC384, Scheme::Ecdsa(Hash::Sha256), LETTER, &signature("ec256-sha256")), Ok(false));
    assert_eq!(verify(EC256, Scheme::Ecdsa(Hash::Sha384), LETTER, &signature("ec384-sha384")), Ok(false));
}

#[test]
fn a_key_of_the_wrong_family_is_refused_not_believed() {
    assert_eq!(
        verify(EC256, Scheme::RsaPkcs1(Hash::Sha256), LETTER, &signature("rsa-sha256")),
        Err(Refused::UnknownKey)
    );
    assert_eq!(verify(RSA, Scheme::Ecdsa(Hash::Sha256), LETTER, &signature("ec256-sha256")), Err(Refused::UnknownKey));
    assert_eq!(verify(ED25519, Scheme::Ecdsa(Hash::Sha256), LETTER, &[0; 64]), Err(Refused::UnknownKey));
    assert_eq!(verify(ED25519, Scheme::RsaPss(Hash::Sha256, 32), LETTER, &[0; 64]), Err(Refused::UnknownKey));
}

#[test]
fn rsa_under_2048_bits_is_refused_even_when_the_signature_is_good() {
    assert_eq!(verify(WEAK, Scheme::RsaPkcs1(Hash::Sha256), LETTER, &signature("weak-sha256")), Err(Refused::WeakKey));
    assert_eq!(verify(WEAK, Scheme::RsaPss(Hash::Sha256, 32), LETTER, &[0; 128]), Err(Refused::WeakKey));
}

#[test]
fn rubbish_in_place_of_a_key_or_a_signature_is_never_good() {
    for key in [&b""[..], b"\x30\x00", &RSA[..RSA.len() - 1], &[0xff; 300]] {
        assert_eq!(
            verify(key, Scheme::RsaPkcs1(Hash::Sha256), LETTER, &signature("rsa-sha256")),
            Err(Refused::UnknownKey)
        );
        assert_eq!(
            verify(key, Scheme::Ecdsa(Hash::Sha256), LETTER, &signature("ec256-sha256")),
            Err(Refused::UnknownKey)
        );
    }
    for bad in [&b""[..], b"\x30\x00", &[0; 64], &[0xff; 512]] {
        assert_eq!(verify(RSA, Scheme::RsaPkcs1(Hash::Sha256), LETTER, bad), Ok(false));
        assert_eq!(verify(RSA, Scheme::RsaPss(Hash::Sha256, 32), LETTER, bad), Ok(false));
        assert_eq!(verify(EC256, Scheme::Ecdsa(Hash::Sha256), LETTER, bad), Ok(false));
        assert_eq!(verify(EC384, Scheme::Ecdsa(Hash::Sha384), LETTER, bad), Ok(false));
    }
}

#[test]
fn hashes_have_their_lengths() {
    for hash in [Hash::Sha256, Hash::Sha384, Hash::Sha512] {
        assert_eq!(hash.digest(LETTER).len(), hash.length());
    }
    assert_eq!(Hash::Sha256.length(), 32);
    assert_eq!(Hash::Sha384.length(), 48);
    assert_eq!(Hash::Sha512.length(), 64);
    assert_ne!(Hash::Sha256.digest(LETTER), Hash::Sha256.digest(CHANGED));
}

#[test]
fn a_key_is_named_by_its_kind() {
    assert_eq!(key_kind(RSA).as_deref(), Some("RSA 2048"));
    assert_eq!(key_kind(WEAK).as_deref(), Some("RSA 1024"));
    assert_eq!(key_kind(EC256).as_deref(), Some("ECDSA P-256"));
    assert_eq!(key_kind(EC384).as_deref(), Some("ECDSA P-384"));
    assert_eq!(key_kind(ED25519), None);
    assert_eq!(key_kind(b""), None);
}
