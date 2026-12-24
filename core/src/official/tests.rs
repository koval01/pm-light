use super::*;
use crate::mapping::ApiAddr;

fn mail(address: &str) -> ApiMessageMeta {
    ApiMessageMeta {
        sender: ApiAddr { name: Some("Proton".into()), address: address.into(), is_proton: 1, display_sender_image: 0 },
        flags: RECEIVED,
        label_ids: vec!["0".into(), "5".into()],
        ..ApiMessageMeta::default()
    }
}

fn marked(mail: &ApiMessageMeta) -> bool {
    is_official(mail, SignatureStatus::Unsigned)
}

#[test]
fn protons_own_mail_is_marked() {
    for address in ["MAILER-DAEMON@proton.me", "no-reply@notify.proton.me", "contact@protonmail.com"] {
        assert!(marked(&mail(address)), "{address}");
    }
    assert!(is_official(&mail("no-reply@proton.me"), SignatureStatus::Valid));
}

#[test]
fn without_protons_word_no_name_or_address_is_enough() {
    for word in [0, 2, 255] {
        let mut forged = mail("no-reply@proton.me");
        forged.sender.is_proton = word;
        assert!(!marked(&forged), "{word}");
    }
}

#[test]
fn an_address_that_is_not_protons_is_not_marked() {
    for address in [
        "",
        "@proton.me",
        "proton.me",
        "no-reply@",
        "no-reply@proton.me.",
        "no-reply@proton.me.evil.example",
        "no-reply@notproton.me",
        "no-reply@evil.example",
        "no-reply@proton.me@evil.example",
        "no-reply@evil.example@proton.me",
        "no-reply@prot\u{43e}n.me",
        "no-reply@proton.me\u{202e}",
        "no-reply@evil.example <x@proton.me",
        " no-reply@proton.me",
        "no-reply@proton.me\n",
    ] {
        assert!(!marked(&mail(address)), "{address:?}");
    }
}

#[test]
fn whatever_speaks_against_a_mail_takes_the_mark_away() {
    for bit in [9, 22, 26, 30, 33, 35] {
        let mut doubted = mail("no-reply@proton.me");
        doubted.flags |= 1 << bit;
        assert!(!marked(&doubted), "bit {bit}");
    }
    let mut ours = mail("no-reply@proton.me");
    ours.flags = 2;
    assert!(!marked(&ours), "a mail not received");
    let mut spam = mail("no-reply@proton.me");
    spam.label_ids.push(SPAM.into());
    assert!(!marked(&spam), "a mail in spam");
    assert!(!is_official(&mail("no-reply@proton.me"), SignatureStatus::Invalid), "a signature that does not hold");
}

#[test]
fn flags_that_say_nothing_of_the_sender_leave_the_mark() {
    for bit in [2, 3, 5, 10, 21, 27, 32] {
        let mut read = mail("no-reply@proton.me");
        read.flags |= 1 << bit;
        assert!(marked(&read), "bit {bit}");
    }
}
