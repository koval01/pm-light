use super::*;
use crate::crypto::session_key::Algorithm;

fn outgoing() -> Outgoing {
    Outgoing {
        draft_id: None,
        from: None,
        to: vec!["a@x.io".into()],
        cc: vec![],
        bcc: vec![],
        subject: "S".into(),
        body: "B".into(),
        mime: "text/html".into(),
        files: vec![],
        existing: vec![],
        parent_id: None,
        action: None,
        deliver_at: None,
        auto_save_contacts: None,
        delay_seconds: None,
        password: None,
        password_hint: None,
        expires_in: None,
        read_receipt: None,
    }
}

fn row(flags: u32, key: &str) -> PublicKeyRow {
    PublicKeyRow { flags, public_key: key.into() }
}

#[test]
fn a_draft_names_its_sender() {
    let payload = draft_payload(&outgoing(), "me@p.me", "Me", "ARMOR");
    assert_eq!(payload["Message"]["Sender"]["Address"], "me@p.me");
    assert_eq!(payload["Message"]["Body"], "ARMOR");
    assert_eq!(payload["Message"]["ToList"][0]["Address"], "a@x.io");
    assert!(payload.get("ParentID").is_none());
}

#[test]
fn a_reply_points_at_its_parent() {
    let mail = Outgoing { parent_id: Some("p".into()), action: Some(1), ..outgoing() };
    let payload = draft_payload(&mail, "me@p.me", "", "A");
    assert_eq!(payload["ParentID"], "p");
    assert_eq!(payload["Action"], 1);
}

#[test]
fn a_read_receipt_is_a_flag() {
    let mail = Outgoing { read_receipt: Some(true), ..outgoing() };
    assert_eq!(draft_payload(&mail, "m", "", "A")["Message"]["Flags"], 65536);
    assert!(draft_payload(&outgoing(), "m", "", "A")["Message"].get("Flags").is_none());
}

#[test]
fn encryption_skips_obsolete_and_barred_keys() {
    let keys = [row(1, "obsolete"), row(3 | 4, "barred"), row(3, "good")];
    assert_eq!(encryption_key_of(&keys), Some("good"));
    assert_eq!(encryption_key_of(&[row(1, "x")]), None);
}

#[test]
fn a_compromised_key_cannot_vouch_but_an_obsolete_one_can() {
    let keys = [row(1, "obsolete"), row(2, "compromised"), row(3, "good")];
    assert_eq!(trusted_keys_of(&keys), ["obsolete", "good"]);
}

#[test]
fn encryption_is_off_only_by_a_good_key_that_says_so() {
    assert!(encryption_is_off(&[row(3 | 4, "barred")]));
    assert!(encryption_is_off(&[row(1, "obsolete"), row(2 | 4, "barred")]));
    for (flags, what) in [(0, "nothing"), (1, "obsolete"), (3, "good"), (1 | 4, "barred, but obsolete")] {
        assert!(!encryption_is_off(&[row(flags, what)]), "{what}");
    }
    assert!(!encryption_is_off(&[row(1 | 4, "barred, but obsolete"), row(3, "good")]), "two keys do not add up");
    assert!(!encryption_is_off(&[]));
}

#[test]
fn a_letter_calls_its_files_signed_only_when_every_one_is() {
    let file = |signed| Uploaded {
        id: "1".into(),
        session_key: RawSessionKey { key: vec![0; 32].into(), algorithm: Algorithm::Aes256 },
        signed,
    };
    assert_eq!(signature_mode(&[]), 1);
    assert_eq!(signature_mode(&[file(true), file(true)]), 1);
    assert_eq!(signature_mode(&[file(true), file(false)]), 0);
}
