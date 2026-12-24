//! Encrypted and signed mail: OpenPGP messages, the packets inside them, encrypted files, signatures and the senders'
//! keys. Each is read from nothing, and as a letter GnuPG made with a piece of it written over, which gets past the
//! armor and the first packets. However it is written over, no signature may be called good of another text.
#![no_main]

use libfuzzer_sys::fuzz_target;
use pm_light_core::{
    crypto::{AddressInput, Crypto, KeySaltRow, SignatureStatus, engine},
    fuzzing::pgp_packets,
    mime::parse_mime,
};
use serde_json::json;
use std::sync::{Arc, LazyLock};

macro_rules! letter {
    ($name:literal) => {
        include_str!(concat!("../../core/src/crypto/pgp_letters/", $name))
    };
}

const ADDRESS: &str = "address-ecc";
const RSA_ADDRESS: &str = "address-rsa";
const SENDER: &str = letter!("sender-ecc.pub.asc");
const CLEARSIGNED: &str = letter!("inline-signed.txt");
/// Letters, the address each came to, and the key of its sender.
const LETTERS: [(&str, &str, &str); 7] = [
    (letter!("signed-inside.pgp"), ADDRESS, SENDER),
    (letter!("signed-twice.pgp"), ADDRESS, SENDER),
    (letter!("unsigned.pgp"), ADDRESS, SENDER),
    (letter!("rsa-recipient.pgp"), RSA_ADDRESS, SENDER),
    (letter!("rsa2048.pgp"), ADDRESS, letter!("sender-rsa2048.pub.asc")),
    (letter!("expired.pgp"), ADDRESS, letter!("expired.pub.asc")),
    (letter!("revoked.pgp"), ADDRESS, letter!("revoked.pub.asc")),
];

struct Desk {
    crypto: Arc<dyn Crypto>,
    /// What each letter says.
    letters: Vec<Vec<u8>>,
    /// A signed part, and the signature beside it.
    signed: Vec<u8>,
    signature: Vec<u8>,
    clearsigned: String,
}

/// The core's test keys, opened once. The samples must read whole before they are changed.
static DESK: LazyLock<Desk> = LazyLock::new(|| {
    let crypto = engine();
    let locked = |id: &str, armored: &str| {
        let key = json!({ "ID": id, "Version": 3, "PrivateKey": armored, "Primary": 1, "Active": 1, "Flags": 3 });
        serde_json::from_value(key).expect("a key as the server gives it")
    };
    let user = || vec![locked("user", include_str!("../../core/src/crypto/test_key.asc"))];
    let salts = [KeySaltRow { id: "user".into(), key_salt: Some("6bIzN4A8bOwmsiEuCPj74g==".into()) }];
    let secret = crypto.key_secret("password", &user(), &salts).expect("the key's secret");
    let address = |id: &str, armored: &str| AddressInput { id: id.into(), keys: vec![locked(id, armored)] };
    let addresses =
        vec![address(ADDRESS, letter!("address-ecc.asc")), address(RSA_ADDRESS, letter!("address-rsa.asc"))];
    crypto.unlock(user(), addresses, &secret).expect("the test keys");
    let open = |armored: &str, address: &str| crypto.decrypt_message(armored, address, &[]).expect("a letter").data;
    let letters = LETTERS.iter().map(|(armored, address, _)| open(armored, address)).collect();
    let part = parse_mime(&open(letter!("multipart-signed.pgp"), ADDRESS)).signed.expect("a signed part");
    let clearsigned = crypto.clearsigned_text(CLEARSIGNED, &[SENDER.to_string()]).expect("a signed text");
    Desk { letters, signed: part.data, signature: part.signature, clearsigned, crypto }
});

/// `sample` with `piece` written over it at `at`.
fn changed(sample: &[u8], at: u16, piece: &[u8]) -> Vec<u8> {
    let start = usize::from(at) % sample.len();
    let end = sample.len().min(start + piece.len());
    [&sample[..start], piece, &sample[end..]].concat()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// A signature of a text holds whichever way its lines end.
fn lines(bytes: &[u8]) -> String {
    text(bytes).replace("\r\n", "\n")
}

fuzz_target!(|input: (u8, u8, u16, &[u8])| {
    let (way, which, at, piece) = input;
    let desk = &*DESK;
    let sender = || vec![SENDER.to_string()];
    match way % 8 {
        0 => pgp_packets(piece),
        1 => {
            let _ = desk.crypto.decrypt_message(&text(piece), ADDRESS, &[text(piece)]);
        }
        2 => {
            let (key_packets, data) = piece.split_at(usize::from(at) % (piece.len() + 1));
            let _ = desk.crypto.decrypt_attachment(key_packets, data, ADDRESS);
        }
        3 | 4 => {
            let which = usize::from(which) % LETTERS.len();
            let (armored, address, sender) = LETTERS[which];
            // Either the letter comes changed, or its sender's key.
            let (armored, sender) = if way % 8 == 3 {
                (text(&changed(armored.as_bytes(), at, piece)), sender.to_string())
            } else {
                (armored.to_string(), text(&changed(sender.as_bytes(), at, piece)))
            };
            if let Ok(opened) = desk.crypto.decrypt_message(&armored, address, &[sender])
                && opened.signature == SignatureStatus::Valid
            {
                assert_eq!(lines(&opened.data), lines(&desk.letters[which]), "a good signature of another letter");
            }
        }
        5 => {
            let signature = changed(&desk.signature, at, piece);
            let _ = desk.crypto.mime_signature(&desk.signed, &signature, &sender());
            let _ = desk.crypto.file_signature(&desk.signed, &text(&signature), &sender());
        }
        6 => {
            let data = changed(&desk.signed, at, piece);
            if desk.crypto.mime_signature(&data, &desk.signature, &sender()) == SignatureStatus::Valid {
                assert_eq!(lines(&data), lines(&desk.signed), "a good signature of another part");
            }
        }
        _ => {
            let armored = text(&changed(CLEARSIGNED.as_bytes(), at, piece));
            if let Some(said) = desk.crypto.clearsigned_text(&armored, &sender()) {
                assert_eq!(
                    lines(said.as_bytes()),
                    lines(desk.clearsigned.as_bytes()),
                    "a good signature of another text"
                );
            }
        }
    }
});
