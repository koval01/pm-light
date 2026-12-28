use super::{crlf, is_mail, two_parts};
use crate::proofs::signed::{Failure, Verdict, check};
use base64::{Engine as _, engine::general_purpose::STANDARD};

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(format!("{}/src/proofs/signed/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

fn verdicts(mail: &[u8]) -> Result<Vec<Verdict>, Failure> {
    check(mail, None).map(|report| report.signers.iter().map(|signer| signer.verdict).collect())
}

#[test]
fn signed_mail_of_both_shapes_is_intact() {
    assert_eq!(verdicts(&fixture("smime-detached.eml")), Ok(vec![Verdict::Intact]));
    assert_eq!(verdicts(&fixture("smime-opaque.eml")), Ok(vec![Verdict::Intact]));
    let opaque = check(&fixture("smime-opaque.eml"), None).unwrap();
    assert!(opaque.attached.unwrap().ends_with(b"A letter to be signed.\r\n"));
}

#[test]
fn the_sender_is_kept_beside_the_certificate() {
    let report = check(&fixture("smime-detached.eml"), None).unwrap();
    assert_eq!(report.sender.as_deref(), Some("ann.rsa@example.org"));
    let email = report.signers.first().unwrap().holder.as_ref().unwrap().email.clone();
    assert_eq!(email.as_deref(), Some("ann.rsa@example.org"));
}

#[test]
fn a_sender_that_tries_tricks_is_shown_without_them() {
    let mail = String::from_utf8(fixture("smime-detached.eml")).unwrap();
    let tricked = mail.replacen("From: ann.rsa@example.org", "From: =?utf-8?B?QW5u4oCuIDxhQGIuYz4=?=\r\n\t<x@y.z>", 1);
    let report = check(tricked.as_bytes(), None).unwrap();
    assert_eq!(report.sender.as_deref(), Some("Ann <a@b.c> <x@y.z>"));
    let silent = mail.replacen("From: ann.rsa@example.org\r\n", "", 1);
    assert_eq!(check(silent.as_bytes(), None).unwrap().sender, None);
}

#[test]
fn a_mail_changed_after_signing_is_a_change() {
    assert_eq!(verdicts(&fixture("smime-changed.eml")), Ok(vec![Verdict::Changed]));
}

/// A mail whose visible part is `part`, and whose signature holds the letter it signs.
fn with_a_letter_inside_the_signature(part: &[u8]) -> Vec<u8> {
    let signature = STANDARD.encode(fixture("ec256-attached.p7m"));
    let head = "Content-Type: multipart/signed; protocol=\"application/pkcs7-signature\"; boundary=b\r\n\r\n--b\r\n";
    let between = "\r\n--b\r\nContent-Type: application/pkcs7-signature\r\nContent-Transfer-Encoding: base64\r\n\r\n";
    [head.as_bytes(), part, between.as_bytes(), signature.as_bytes(), b"\r\n--b--\r\n"].concat()
}

#[test]
fn a_signature_of_a_letter_inside_it_does_not_vouch_for_the_one_shown() {
    let changed = with_a_letter_inside_the_signature(&fixture("letter-changed.txt"));
    assert_eq!(verdicts(&changed), Ok(vec![Verdict::Changed]));
    let honest = with_a_letter_inside_the_signature(&fixture("letter.txt"));
    assert_eq!(verdicts(&honest), Ok(vec![Verdict::Intact]));
}

#[test]
fn a_mail_saved_with_bare_line_feeds_is_still_the_mail_that_was_signed() {
    let bare: Vec<u8> = fixture("smime-detached.eml").into_iter().filter(|byte| *byte != b'\r').collect();
    assert_eq!(verdicts(&bare), Ok(vec![Verdict::Intact]));
    let bare: Vec<u8> = fixture("smime-opaque.eml").into_iter().filter(|byte| *byte != b'\r').collect();
    assert_eq!(verdicts(&bare), Ok(vec![Verdict::Intact]));
}

#[test]
fn an_extra_space_in_the_signed_part_is_a_change() {
    let mail = String::from_utf8(fixture("smime-detached.eml")).unwrap();
    let spaced = mail.replacen("A letter to be signed.", "A letter to be signed. ", 1);
    assert_eq!(verdicts(spaced.as_bytes()), Ok(vec![Verdict::Changed]));
}

#[test]
fn mail_that_is_not_signed_is_named_as_such() {
    let plain = b"From: a@b.c\r\nContent-Type: text/plain\r\n\r\nHello\r\n";
    assert_eq!(verdicts(plain), Err(Failure::NotSignedMail));
    let pgp = b"Content-Type: multipart/signed; protocol=\"application/pgp-signature\"; boundary=x\r\n\r\n--x\r\n\r\na\r\n--x\r\n\r\nb\r\n--x--\r\n";
    assert_eq!(verdicts(pgp), Err(Failure::NotSignedMail));
    let other = b"Content-Type: application/pkcs7-mime; smime-type=certs-only\r\n\r\nAAAA\r\n";
    assert_eq!(verdicts(other), Err(Failure::NotSignedMail));
}

#[test]
fn encrypted_mail_is_named_as_such() {
    for kind in ["enveloped-data", "authEnveloped-data"] {
        let mail = format!("Content-Type: application/pkcs7-mime; smime-type={kind}\r\n\r\nAAAA\r\n");
        assert_eq!(verdicts(mail.as_bytes()), Err(Failure::Encrypted), "{kind}");
    }
}

#[test]
fn a_signed_mail_with_its_parts_missing_is_unreadable() {
    let head = "Content-Type: multipart/signed; protocol=\"application/pkcs7-signature\"";
    let no_boundary = format!("{head}\r\n\r\n--x\r\n\r\na\r\n--x\r\n\r\nb\r\n--x--\r\n");
    assert_eq!(verdicts(no_boundary.as_bytes()), Err(Failure::Unreadable));
    let one_part = format!("{head}; boundary=x\r\n\r\n--x\r\n\r\na\r\n--x--\r\n");
    assert_eq!(verdicts(one_part.as_bytes()), Err(Failure::Unreadable));
    let rubbish = format!(
        "{head}; boundary=x\r\n\r\n--x\r\n\r\na\r\n--x\r\nContent-Transfer-Encoding: base64\r\n\r\n!!\r\n--x--\r\n"
    );
    assert_eq!(verdicts(rubbish.as_bytes()), Err(Failure::Unreadable));
}

#[test]
fn the_parts_are_cut_where_the_standard_says() {
    let body = b"preamble\r\n--b\r\nfirst\r\n--b is no delimiter here\r\n--b\r\nsecond\r\n--b--\r\nafter";
    // A line that only starts with the boundary is text, as RFC 2046 has it.
    assert_eq!(two_parts(body, "b"), Some((&b"first\r\n--b is no delimiter here"[..], &b"second"[..])));
    let padded = b"--b \t\r\nfirst\r\n--b\t\r\nsecond\r\n--b-- \r\n";
    assert_eq!(two_parts(padded, "b"), Some((&b"first"[..], &b"second"[..])));
    let body = b"--b\r\nfirst\r\n\r\n--b\r\nsecond\r\n--b--\r\n";
    assert_eq!(two_parts(body, "b"), Some((&b"first\r\n"[..], &b"second"[..])));
    let body = b"--b\r\na --b\r\n--b\r\nsecond\r\n--b--";
    assert_eq!(two_parts(body, "b"), Some((&b"a --b"[..], &b"second"[..])));
    assert_eq!(two_parts(b"--b\r\nonly\r\n--b--\r\n", "b"), None);
    assert_eq!(two_parts(b"", "b"), None);
    assert_eq!(two_parts(b"--b--b--b", "b"), None);
    // Only the first two parts are taken, however many follow.
    let three = b"--b\r\nfirst\r\n--b\r\nsecond\r\n--b\r\nthird\r\n--b--\r\n";
    assert_eq!(two_parts(three, "b"), Some((&b"first"[..], &b"second"[..])));
    // Delimiters with nothing between them: no line ending to take off.
    assert_eq!(two_parts(b"--b\r\n--b\r\n--b--", "b"), None);
}

#[test]
fn line_endings_become_crlf_and_crlf_stays() {
    assert_eq!(crlf(b"a\nb\r\nc\n\n"), b"a\r\nb\r\nc\r\n\r\n");
    assert_eq!(crlf(b"\n"), b"\r\n");
    assert_eq!(crlf(b"a\rb"), b"a\rb");
    assert_eq!(crlf(b""), b"");
}

#[test]
fn a_mail_is_known_by_its_headers() {
    assert!(is_mail(b"Content-Type: text/plain\r\n\r\nx"));
    assert!(is_mail(b"From: a\nContent-Type: text/plain\n\nx"));
    assert!(!is_mail(b"From: a\r\n\r\nx"));
    assert!(!is_mail(b" Content-Type: text/plain\r\n\r\nx"));
    assert!(!is_mail(b""));
    // Headers within the first 16 KiB are looked for, and those past it are not.
    let mut long = vec![b'X'; 15 * 1024];
    long.extend(b": y\r\nContent-Type: text/plain\r\n\r\n");
    assert!(is_mail(&long));
    let mut late = vec![b'X'; 17 * 1024];
    late.extend(b": y\r\nContent-Type: text/plain\r\n\r\n");
    assert!(!is_mail(&late));
}
