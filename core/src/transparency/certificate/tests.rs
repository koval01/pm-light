use super::*;
use crate::transparency::logs::tests::logs;

/// From August 2026, and from July: real certificates of Proton's, one from each authority.
const ZEROSSL: &str = include_str!("../samples/epoch-6590.pem");
const ZEROSSL_NAME: &str =
    "5670a4b95d66dcc9857445b1c9e6d807.64f6d25c626f49e2c171761e1447a82f.1786453876.6590.1.keytransparency.ch";
const ZEROSSL_ISSUED: u64 = 1_786_406_400;
const ENCRYPT: &str = include_str!("../samples/epoch-6500.pem");
const ENCRYPT_NAME: &str =
    "99f32f15d517a8e398058a089156d3eb.d25e6470e55717dbcf0d8429fad71e41.1785143442.6500.1.keytransparency.ch";
const ENCRYPT_ISSUED: u64 = 1_785_139_957;
const DAY: u64 = 24 * 60 * 60;

#[test]
fn both_authorities_are_taken() {
    assert_eq!(check(ZEROSSL, 1, ZEROSSL_NAME, ZEROSSL_ISSUED + DAY, &logs()), Ok(ZEROSSL_ISSUED));
    assert_eq!(check(ENCRYPT, 0, ENCRYPT_NAME, ENCRYPT_ISSUED + DAY, &logs()), Ok(ENCRYPT_ISSUED));
}

#[test]
fn a_certificate_is_good_for_three_days() {
    assert_eq!(check(ENCRYPT, 0, ENCRYPT_NAME, ENCRYPT_ISSUED + 3 * DAY, &logs()), Ok(ENCRYPT_ISSUED));
    assert_eq!(check(ENCRYPT, 0, ENCRYPT_NAME, ENCRYPT_ISSUED + 3 * DAY + 1, &logs()), Err(Fault::Old));
}

#[test]
fn a_certificate_from_another_authority_is_refused() {
    for (text, name, issuers) in [(ZEROSSL, ZEROSSL_NAME, [0, 2]), (ENCRYPT, ENCRYPT_NAME, [1, 2])] {
        for issuer in issuers {
            assert_eq!(check(text, issuer, name, ZEROSSL_ISSUED + 1, &logs()), Err(Fault::Certificate));
        }
    }
}

#[test]
fn a_certificate_of_another_time_is_refused() {
    for now in [0, ZEROSSL_ISSUED - 1, ZEROSSL_ISSUED + 365 * DAY, u64::MAX] {
        assert_eq!(check(ZEROSSL, 1, ZEROSSL_NAME, now, &logs()), Err(Fault::Certificate));
    }
}

#[test]
fn a_chain_with_a_link_missing_or_strange_is_refused() {
    let end = "-----END CERTIFICATE-----";
    let (own, _) = ZEROSSL.split_once(end).unwrap();
    let (_, others) = ENCRYPT.split_once(end).unwrap();
    for text in [format!("{own}{end}\n"), format!("{own}{end}\n{others}")] {
        assert_eq!(check(&text, 1, ZEROSSL_NAME, ZEROSSL_ISSUED + DAY, &logs()), Err(Fault::Certificate));
    }
}

#[test]
fn a_certificate_for_another_root_is_refused() {
    assert_eq!(check(ENCRYPT, 0, ZEROSSL_NAME, ENCRYPT_ISSUED + DAY, &logs()), Err(Fault::Name));
}

#[test]
fn only_one_long_name_may_stand_in_a_certificate() {
    let stands = |names: &[&str]| stands_for(names.iter().copied(), "aaaa.bbbb");
    assert!(stands(&["short", "aaaa.bbbb"]));
    assert!(stands(&["aaaa.bbbb", "short"]));
    assert!(!stands(&[]));
    assert!(!stands(&["short"]));
    assert!(!stands(&["aaaa.bbbb", "aaaa.cccc"]));
    assert!(!stands(&["aaaa.bbbb", "longer.aaaa.bbbb"]));
}

#[test]
fn what_no_known_log_saw_is_refused() {
    assert_eq!(check(ENCRYPT, 0, ENCRYPT_NAME, ENCRYPT_ISSUED + DAY, &Logs::default()), Err(Fault::Logs));
}

#[test]
fn text_without_a_certificate_is_refused() {
    let broken = "-----BEGIN CERTIFICATE-----\nAAAA\n-----END CERTIFICATE-----\n";
    let cut = "-----BEGIN CERTIFICATE-----\nAAAA\n";
    for text in ["", "no certificate", broken, cut] {
        assert_eq!(check(text, 0, ENCRYPT_NAME, ENCRYPT_ISSUED + DAY, &logs()), Err(Fault::Unreadable));
    }
}

#[test]
fn a_chain_has_a_limit() {
    let padded = |length: usize| format!("{ENCRYPT}{}", "\n".repeat(length - ENCRYPT.len()));
    let answer = |text: &str| check(text, 0, ENCRYPT_NAME, ENCRYPT_ISSUED + DAY, &logs());
    assert_eq!(answer(&padded(64 * 1024)), Ok(ENCRYPT_ISSUED));
    assert_eq!(answer(&padded(64 * 1024 + 1)), Err(Fault::Unreadable));
}
