use super::super::super::tests::{mailbox_at, runtime};
use crate::crypto::{SignatureStatus, tests::letters};
use crate::model::Message;
use crate::test_server::serve;
use std::sync::Arc;

macro_rules! letter {
    ($name:literal) => {
        include_str!(concat!("../../../crypto/pgp_letters/", $name))
    };
}

/// The message `m1` as Proton gives it, PGP/MIME from outside, opened with the sender's keys being `senders`.
fn opened(body: &str, senders: &[&str]) -> Arc<Message> {
    opened_with_subject(body, senders, "")
}

/// As `opened`, with the subject the server shows.
fn opened_with_subject(body: &str, senders: &[&str], subject: &str) -> Arc<Message> {
    let message = serde_json::json!({"Code": 1000, "Message": {
        "ID": "m1", "Subject": subject, "Body": body, "MIMEType": "multipart/mixed", "AddressID": "address-ecc",
        "Sender": {"Address": "sender@example.org"},
    }})
    .to_string();
    let keys: Vec<_> = senders.iter().map(|key| serde_json::json!({"Flags": 3, "PublicKey": key})).collect();
    let keys = serde_json::json!({"Code": 1000, "RecipientType": 2, "Keys": keys}).to_string();
    let server = serve(move |path, _| {
        if path.starts_with("/mail/v4/messages/m1") {
            Some((200, message.clone()))
        } else if path.starts_with("/core/v4/keys") {
            Some((200, keys.clone()))
        } else {
            None
        }
    });
    let working = runtime();
    let _inside = working.enter();
    let (service, _) = mailbox_at(&server.base);
    letters::unlock(&*service.crypto);
    working.block_on(service.message("m1")).unwrap()
}

fn file_names(message: &Message) -> Vec<&str> {
    message.attachments.iter().map(|file| file.name.as_str()).collect()
}

#[test]
fn a_mail_signed_in_its_mime_is_checked_and_its_signature_is_no_file() {
    let message = opened(letter!("multipart-signed.pgp"), &[letter!("sender-ecc.pub.asc")]);
    assert_eq!(message.signature, SignatureStatus::Valid);
    assert_eq!(file_names(&message), ["notes.txt"]);
    assert_eq!(message.body.trim(), "A letter from GnuPG.");
}

#[test]
fn a_mime_signature_by_someone_else_is_not_the_senders() {
    let message = opened(letter!("multipart-signed.pgp"), &[letter!("stranger.pub.asc")]);
    assert_eq!(message.signature, SignatureStatus::Invalid);
}

#[test]
fn a_mime_signature_with_no_key_of_the_senders_is_unknown() {
    assert_eq!(opened(letter!("multipart-signed.pgp"), &[]).signature, SignatureStatus::Unknown);
}

/// As Proton's web client: the encrypted message's own signature is read first, and the MIME's only without one.
#[test]
fn the_signature_of_the_encrypted_message_comes_first() {
    let message = opened(letter!("signed-twice.pgp"), &[letter!("sender-ecc.pub.asc")]);
    assert_eq!(message.signature, SignatureStatus::Valid);
    assert_eq!(file_names(&message), ["notes.txt"]);
}

#[test]
fn a_mail_signed_nowhere_stays_unsigned() {
    let message = opened(letter!("unsigned.pgp"), &[letter!("sender-ecc.pub.asc")]);
    assert_eq!(message.signature, SignatureStatus::Unsigned);
}

/// As Proton's web client: a server's subject of "..." stands for the one inside, shown apart.
#[test]
fn the_subject_inside_the_encryption_is_read_when_the_servers_is_a_placeholder() {
    let message = opened_with_subject(letter!("protected-subject.pgp"), &[letter!("sender-ecc.pub.asc")], "...");
    assert_eq!(message.protected_subject.as_deref(), Some("The plan for Monday"));
    assert_eq!(message.meta.subject, "...");
}

#[test]
fn a_subject_the_server_knows_is_not_replaced() {
    let message = opened_with_subject(letter!("protected-subject.pgp"), &[letter!("sender-ecc.pub.asc")], "Monday");
    assert_eq!(message.protected_subject, None);
}

#[test]
fn a_mail_with_no_subject_inside_has_none() {
    let message = opened_with_subject(letter!("unsigned.pgp"), &[letter!("sender-ecc.pub.asc")], "...");
    assert_eq!(message.protected_subject, None);
}
