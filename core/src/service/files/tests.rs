use super::super::tests::{a_kept_attachment, a_message, runtime, signed_in};
use super::*;
use crate::crypto::{engine, tests as keys};

const SENDER: &str = "ann@example.com";

/// A service that knows the sender's key, and a file the sender signed.
fn signed_file(data: &[u8]) -> (std::sync::Arc<Service>, Attachment) {
    let (service, _) = signed_in();
    let sender = engine();
    let key = keys::unlock_example(&*sender);
    let made = sender.encrypt_attachment(data, keys::ADDRESS).unwrap();
    service.sender_keys.lock().insert(SENDER.to_string(), vec![key]);
    let signature = Some(keys::armored_signature(&made.signature));
    (service, Attachment { signed: true, signature, ..a_kept_attachment() })
}

#[test]
fn a_file_is_judged_by_its_senders_key() {
    let (service, file) = signed_file(b"the contract");
    runtime().block_on(async {
        let senders = service.sender_keys_of(SENDER).await;
        assert_eq!(service.signature_of(&file, b"the contract", &senders).await, SignatureStatus::Valid);
        assert_eq!(service.signature_of(&file, b"another one", &senders).await, SignatureStatus::Invalid);
        assert_eq!(service.signature_of(&file, b"the contract", &[]).await, SignatureStatus::Unknown);
        let bare = Attachment { signature: None, ..file };
        assert_eq!(service.signature_of(&bare, b"the contract", &senders).await, SignatureStatus::Unsigned);
    });
}

#[test]
fn a_file_inside_the_mails_body_is_under_the_mails_signature() {
    let (service, _) = signed_in();
    let mut message = a_message();
    let packed = crate::mime::MimeAttachment {
        name: "a.txt".into(),
        mime: "text/plain".into(),
        content_id: None,
        inline: false,
        data: b"words".to_vec(),
    };
    service.remember_mime_files(&message.meta.id, vec![packed]);
    let file = Attachment { id: "mime-0".into(), ..a_kept_attachment() };
    for signature in [SignatureStatus::Invalid, SignatureStatus::Valid] {
        message.signature = signature;
        let opened = runtime().block_on(service.checked_attachment(&message, &file)).unwrap();
        assert_eq!(opened, (b"words".to_vec(), signature));
    }
}

#[test]
fn a_file_that_is_not_what_was_signed_does_not_go_on_in_another_letter() {
    let (service, _) = signed_in();
    let mut message = a_message();
    let packed = crate::mime::MimeAttachment {
        name: "a.txt".into(),
        mime: "text/plain".into(),
        content_id: None,
        inline: false,
        data: b"words".to_vec(),
    };
    service.remember_mime_files(&message.meta.id, vec![packed]);
    let file = Attachment { id: "mime-0".into(), ..a_kept_attachment() };
    for (signature, goes) in [
        (SignatureStatus::Invalid, false),
        (SignatureStatus::Valid, true),
        (SignatureStatus::Unknown, true),
        (SignatureStatus::Unsigned, true),
    ] {
        message.signature = signature;
        let data = runtime().block_on(service.attachment_to_forward(&message, &file));
        assert_eq!(data.ok(), goes.then(|| b"words".to_vec()), "{signature:?}");
    }
}

#[test]
fn mail_stored_before_signatures_were_kept_is_asked_for_again() {
    let (service, file) = signed_file(b"x");
    let mut message = a_message();
    message.attachments = vec![file];
    assert!(!service.must_ask_again(&message));
    message.attachments = vec![Attachment { signed: true, ..a_kept_attachment() }];
    assert!(service.must_ask_again(&message));
    message.attachments = vec![a_kept_attachment()];
    assert!(!service.must_ask_again(&message), "a file no one signed has nothing to ask for");
}

/// A picture of the mail's own that is not what the sender signed is not drawn as part of the mail.
#[test]
fn a_changed_picture_is_not_put_into_the_mail() {
    let png = crate::safety::tests::PNG_1X1.to_vec();
    for (signed, shown) in [(png.clone(), true), (b"another picture".to_vec(), false)] {
        let (service, file) = signed_file(&signed);
        let packed = crate::mime::MimeAttachment {
            name: "a.png".into(),
            mime: "image/png".into(),
            content_id: None,
            inline: true,
            data: png.clone(),
        };
        service.remember_mime_files("mail", vec![packed]);
        let file = Attachment { id: "mime-0".into(), mime: "image/png".into(), content_id: Some("one".into()), ..file };
        let (page, _) = runtime().block_on(async {
            let senders = service.sender_keys_of(SENDER).await;
            service.inline_images(r#"<img src="cid:one">"#, &[file], "mail", "", &senders).await
        });
        assert_eq!(!page.contains("cid:one"), shown, "{page}");
    }
}
