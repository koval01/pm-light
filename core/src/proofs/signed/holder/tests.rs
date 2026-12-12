use super::{Holder, Vouched};
use crate::proofs::signed::check;

fn holder(name: &str) -> Holder {
    let signature = std::fs::read(format!("{}/src/proofs/signed/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    let letter =
        std::fs::read(format!("{}/src/proofs/signed/fixtures/letter.txt", env!("CARGO_MANIFEST_DIR"))).unwrap();
    check(&signature, Some(&letter)).unwrap().signers.into_iter().next().unwrap().holder.unwrap()
}

#[test]
fn a_certificate_is_read_for_the_page() {
    let holder = holder("rsa-sha256.p7s");
    assert_eq!(holder.name.as_deref(), Some("Ann rsa"));
    assert_eq!(holder.email.as_deref(), Some("ann.rsa@example.org"));
    assert_eq!(holder.organization.as_deref(), Some("Sample Signers"));
    assert_eq!(holder.issuer.as_deref(), Some("Sample Root"));
    assert_eq!(holder.key.as_deref(), Some("RSA 2048"));
    assert!(holder.valid_from.unwrap() < holder.valid_until.unwrap());
    assert_eq!(holder.vouched, Vouched::ByIncludedIssuer);
}

#[test]
fn a_fingerprint_is_the_sha256_of_the_certificate() {
    let fingerprint = holder("rsa-sha256.p7s").fingerprint;
    assert_eq!(fingerprint.len(), 32 * 3 - 1);
    assert!(fingerprint.split(':').all(|pair| pair.len() == 2 && pair.chars().all(|c| c.is_ascii_hexdigit())));
    assert_eq!(fingerprint, fingerprint.to_uppercase());
    assert_ne!(fingerprint, holder("ec256-sha256.p7s").fingerprint);
    assert_eq!(fingerprint, holder("rsa-no-attributes.p7s").fingerprint);
}

#[test]
fn an_address_only_among_other_names_is_found_there() {
    let holder = holder("san-only.p7s");
    assert_eq!(holder.email.as_deref(), Some("ann.san@example.org"));
    assert_eq!(holder.name.as_deref(), Some("Ann san"));
}

#[test]
fn a_name_written_to_mislead_is_shown_without_its_tricks() {
    let holder = holder("hostile-names.p7s");
    assert_eq!(holder.name.as_deref(), Some("Annfdp.exe"));
    assert_eq!(holder.organization.as_deref(), Some("Long".repeat(15).as_str()));
    assert_eq!(holder.email, None);
}

#[test]
fn keys_are_named_by_kind() {
    assert_eq!(holder("ec256-sha256.p7s").key.as_deref(), Some("ECDSA P-256"));
    assert_eq!(holder("ec384-sha384.p7s").key.as_deref(), Some("ECDSA P-384"));
    assert_eq!(holder("weak-rsa.p7s").key.as_deref(), Some("RSA 1024"));
}

#[test]
fn validity_includes_both_of_its_ends() {
    let holder = Holder { valid_from: Some(100), valid_until: Some(200), ..holder("rsa-sha256.p7s") };
    assert!(!holder.valid_at(99));
    assert!(holder.valid_at(100));
    assert!(holder.valid_at(150));
    assert!(holder.valid_at(200));
    assert!(!holder.valid_at(201));
    let open = Holder { valid_from: None, ..holder.clone() };
    assert!(!open.valid_at(150));
    let endless = Holder { valid_until: None, ..holder };
    assert!(!endless.valid_at(150));
}
