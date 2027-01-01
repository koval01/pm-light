//! Against Proton's own example key, so these prove more than self-consistency.

use super::*;
use crate::send::{self, PasswordProtection, Recipient, Uploaded};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use proton_crypto_account::{
    keys::{ArmoredPrivateKey, DecryptedAddressKey, KeyFlag, KeyId, LocalAddressKey},
    proton_crypto::crypto::KeyGeneratorAlgorithm,
};

const LOCKED_USER_KEY: &str = include_str!("test_key.asc");
const USER_KEY_ID: &str = "aTdvCsWuv2V_YQQ5nLKsWPkHWMrlHfUxL9aTWakz6blhwI0q_j4MKnxO29xMQ4slCRvo3lFLE8ljb3kvMP2PQQ==";
const USER_KEY_SALT: &str = "6bIzN4A8bOwmsiEuCPj74g==";
const PASSWORD: &str = "password";
pub const ADDRESS: &str = "address-1";

fn locked_user_key() -> LockedKey {
    LockedKey {
        id: KeyId::from(USER_KEY_ID),
        version: 3,
        private_key: ArmoredPrivateKey::from(LOCKED_USER_KEY),
        token: None,
        signature: None,
        activation: None,
        primary: true,
        active: true,
        flags: None,
        recovery_secret: None,
        recovery_secret_signature: None,
        address_forwarding_id: None,
    }
}

fn salts() -> Vec<KeySaltRow> {
    vec![KeySaltRow { id: USER_KEY_ID.into(), key_salt: Some(USER_KEY_SALT.into()) }]
}

struct Fixture {
    crypto: Arc<dyn Crypto>,
    public_key: String,
}

/// A user key from Proton's example, with a fresh address key locked to it as the server would.
fn fixture() -> Fixture {
    let crypto = engine();
    let public_key = unlock_example(&*crypto);
    Fixture { crypto, public_key }
}

/// Proton's answer about an account that holds the example user key, and the secret that opens it.
pub fn example_user() -> (String, Vec<u8>) {
    let answer = serde_json::json!({ "Code": 1000, "User": { "Keys": [locked_user_key()] } });
    (answer.to_string(), engine().key_secret(PASSWORD, &[locked_user_key()], &salts()).unwrap())
}

/// Unlocks Proton's example user key in `crypto`, and a fresh address key of `ADDRESS` under it. Gives that key's
/// public half.
pub fn unlock_example(crypto: &dyn Crypto) -> String {
    let secret = crypto.key_secret(PASSWORD, &[locked_user_key()], &salts()).unwrap();
    let pgp = new_pgp_provider();
    let users = UserKeys::new(vec![locked_user_key()]).unlock(&pgp, &KeySecret::new(secret.clone())).unlocked_keys;
    let local = LocalAddressKey::generate(
        &pgp,
        "user@proton.me",
        KeyGeneratorAlgorithm::default(),
        KeyFlag::default(),
        true,
        &users[0],
    )
    .unwrap();
    let locked = LockedKey {
        id: KeyId::from("address-key"),
        version: 3,
        private_key: local.private_key,
        token: local.token,
        signature: local.signature,
        activation: None,
        primary: true,
        active: true,
        flags: Some(KeyFlag::default()),
        recovery_secret: None,
        recovery_secret_signature: None,
        address_forwarding_id: None,
    };
    let unlocked = AddressKeys::new(vec![locked.clone()]).unlock(&pgp, &users, None).unlocked_keys;
    let public_key = pgp.public_key_export(&unlocked[0].public_key, DataEncoding::Armor).unwrap();
    let public_key = String::from_utf8(public_key.as_ref().to_vec()).unwrap();
    crypto
        .unlock(vec![locked_user_key()], vec![AddressInput { id: ADDRESS.into(), keys: vec![locked] }], &secret)
        .unwrap();
    public_key
}

/// What the server makes of ordinary mail: the package names its key openly.
pub fn open_with_named_key(key: &RawSessionKey, data: &[u8]) -> Vec<u8> {
    let pgp = new_pgp_provider();
    let key = key.import(&pgp).unwrap();
    pgp.new_decryptor().with_session_key(key).decrypt(data, DataEncoding::Bytes).unwrap().into_vec()
}

/// What someone outside Proton makes of mail sent with a password.
pub fn open_with_password(packets: &[u8], data: &[u8], password: &str) -> Vec<u8> {
    let pgp = new_pgp_provider();
    let key = pgp.new_decryptor().with_passphrase(password).decrypt_session_key(packets).unwrap();
    pgp.new_decryptor().with_session_key(key).decrypt(data, DataEncoding::Bytes).unwrap().into_vec()
}

/// A modulus signed by Proton, from its own test vectors.
pub fn signed_modulus() -> String {
    let vectors: serde_json::Value = serde_json::from_str(include_str!("test_vectors.json")).unwrap();
    vectors["modulus"].as_str().unwrap().to_string()
}

/// A detached signature as Proton's server gives it, in armor.
pub fn armored_signature(signature: &[u8]) -> String {
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    format!("-----BEGIN PGP SIGNATURE-----\n\n{}\n-----END PGP SIGNATURE-----\n", STANDARD.encode(signature))
}

fn other_public_key() -> String {
    let pgp = new_pgp_provider();
    let secret = engine().key_secret(PASSWORD, &[locked_user_key()], &salts()).unwrap();
    let users = UserKeys::new(vec![locked_user_key()]).unlock(&pgp, &KeySecret::new(secret)).unlocked_keys;
    let exported = pgp.public_key_export(&users[0].public_key, DataEncoding::Armor).unwrap();
    String::from_utf8(exported.as_ref().to_vec()).unwrap()
}

#[test]
fn opens_proton_example_key_with_its_salt_and_password() {
    assert!(fixture().crypto.has_keys_for(ADDRESS));
}

#[test]
fn a_wrong_password_opens_nothing() {
    let crypto = engine();
    let secret = crypto.key_secret("wrong", &[locked_user_key()], &salts()).unwrap();
    assert!(crypto.unlock(vec![locked_user_key()], vec![], &secret).is_err());
}

#[test]
fn an_account_without_a_salt_uses_the_password_itself() {
    let secret = engine().key_secret("plain", &[locked_user_key()], &[]).unwrap();
    assert_eq!(secret, b"plain");
}

/// The next one in the list was called primary in its place.
#[test]
fn a_primary_key_that_did_not_open_leaves_no_other_called_primary() {
    let crypto = engine();
    let secret = crypto.key_secret(PASSWORD, &[locked_user_key()], &salts()).unwrap();
    let broken =
        LockedKey { id: KeyId::from("broken"), private_key: ArmoredPrivateKey::from("not a key"), ..locked_user_key() };
    let second = LockedKey { primary: false, ..locked_user_key() };
    crypto.unlock(vec![second, broken], vec![], &secret).unwrap();
    let opened: Vec<_> = crypto.key_fingerprints().iter().map(|key| key.primary).collect();
    assert_eq!(opened, [false]);
    crypto.unlock(vec![locked_user_key()], vec![], &secret).unwrap();
    assert!(crypto.key_fingerprints().iter().all(|key| key.primary));
}

#[test]
fn inactive_keys_stay_locked() {
    let crypto = engine();
    let secret = crypto.key_secret(PASSWORD, &[locked_user_key()], &salts()).unwrap();
    let inactive = LockedKey { active: false, ..locked_user_key() };
    assert!(crypto.unlock(vec![inactive], vec![], &secret).is_err());
}

#[test]
fn a_body_survives_the_round_trip_with_a_valid_signature() {
    let f = fixture();
    let text = "<p>Café 😀</p>";
    let material = f.crypto.encrypt_body(text, ADDRESS, None).unwrap();
    let opened = f.crypto.decrypt_message(&material.armored, ADDRESS, std::slice::from_ref(&f.public_key)).unwrap();
    assert_eq!(opened.data, text.as_bytes());
    assert_eq!(opened.signature, SignatureStatus::Valid);
}

#[test]
fn a_stranger_key_makes_a_signature_invalid_not_valid() {
    let f = fixture();
    let material = f.crypto.encrypt_body("x", ADDRESS, None).unwrap();
    let opened = f.crypto.decrypt_message(&material.armored, ADDRESS, &[other_public_key()]).unwrap();
    assert_ne!(opened.signature, SignatureStatus::Valid);
}

#[test]
fn with_no_key_to_check_a_signature_stays_unknown() {
    let f = fixture();
    let material = f.crypto.encrypt_body("x", ADDRESS, None).unwrap();
    let opened = f.crypto.decrypt_message(&material.armored, ADDRESS, &[]).unwrap();
    assert_eq!(opened.signature, SignatureStatus::Unknown);
}

#[test]
fn a_scheduled_body_is_signed_for_its_delivery_time() {
    let f = fixture();
    let later = seconds_now() + 3600;
    let material = f.crypto.encrypt_body("x", ADDRESS, Some(later)).unwrap();
    let opened = f.crypto.decrypt_message(&material.armored, ADDRESS, std::slice::from_ref(&f.public_key)).unwrap();
    assert_eq!(opened.signature, SignatureStatus::Valid);
}

#[test]
fn an_attachment_survives_the_round_trip() {
    let f = fixture();
    let data: Vec<u8> = (0..=255).cycle().take(100_000).collect();
    let a = f.crypto.encrypt_attachment(&data, ADDRESS).unwrap();
    assert_eq!(f.crypto.decrypt_attachment(&a.key_packets, &a.data_packet, ADDRESS).unwrap(), data);
    assert!(!a.signature.is_empty());
}

/// Anyone with a person's public key can encrypt a file to them, and only its signature tells whose it is.
#[test]
fn a_file_changed_after_it_was_signed_is_found_out() {
    let f = fixture();
    let a = f.crypto.encrypt_attachment(b"the contract", ADDRESS).unwrap();
    let signature = armored_signature(&a.signature);
    let keys = std::slice::from_ref(&f.public_key);
    assert_eq!(f.crypto.file_signature(b"the contract", &signature, keys), SignatureStatus::Valid);
    assert_eq!(f.crypto.file_signature(b"the Contract", &signature, keys), SignatureStatus::Invalid);
    assert_eq!(f.crypto.file_signature(b"the contract", &signature, &[]), SignatureStatus::Unknown, "no key to ask");
    let other = [other_public_key()];
    assert_eq!(f.crypto.file_signature(b"the contract", &signature, &other), SignatureStatus::Unknown, "not theirs");
    for broken in ["", "junk", "-----BEGIN PGP SIGNATURE-----"] {
        assert_eq!(f.crypto.file_signature(b"the contract", broken, keys), SignatureStatus::Invalid, "{broken}");
    }
}

#[test]
fn a_session_key_can_be_recovered_from_its_key_packet() {
    let f = fixture();
    let a = f.crypto.encrypt_attachment(b"x", ADDRESS).unwrap();
    let recovered = f.crypto.session_key(&a.key_packets, ADDRESS).unwrap();
    assert_eq!(recovered.key, a.session_key.key);
    assert_eq!(recovered.algorithm, session_key::Algorithm::Aes256);
}

#[test]
fn a_rewrapped_session_key_opens_the_shared_data_packet() {
    let f = fixture();
    let material = f.crypto.encrypt_body("shared", ADDRESS, None).unwrap();
    let packet = f.crypto.wrap_for_key(&material.session_key, &f.public_key).unwrap();
    let opened = f.crypto.decrypt_attachment(&packet, &material.data_packet, ADDRESS).unwrap();
    assert_eq!(opened, b"shared");
}

#[test]
fn a_password_opens_a_session_key_and_a_wrong_one_does_not() {
    let f = fixture();
    let material = f.crypto.encrypt_body("secret", ADDRESS, None).unwrap();
    let packet = f.crypto.wrap_for_password(&material.session_key, "correct horse").unwrap();
    let pgp = new_pgp_provider();
    let opened = pgp.new_decryptor().with_passphrase("correct horse").decrypt_session_key(&packet).unwrap();
    let (key, _) = pgp.session_key_export(&opened).unwrap();
    assert_eq!(key.as_ref(), &material.session_key.key[..]);
    // A packet sealed by a password carries no check of its own (OpenPGP's SKESK v4): a wrong password is usually
    // refused, but now and then opens it into some other key. It never yields the real one, and the mail it holds
    // stays shut, since its data packet is checked.
    for _ in 0..3 {
        let material = f.crypto.encrypt_body("secret", ADDRESS, None).unwrap();
        let packet = f.crypto.wrap_for_password(&material.session_key, "correct horse").unwrap();
        if let Ok(opened) = pgp.new_decryptor().with_passphrase("wrong").decrypt_session_key(&packet) {
            let (key, _) = pgp.session_key_export(&opened).unwrap();
            assert_ne!(key.as_ref(), &material.session_key.key[..], "a wrong password opened the real key");
        }
    }
}

#[test]
fn enc_token_hides_the_token_under_the_password() {
    let f = fixture();
    let armored = f.crypto.encrypt_for_password("token", "pw").unwrap();
    let opened =
        new_pgp_provider().new_decryptor().with_passphrase("pw").decrypt(&armored, DataEncoding::Armor).unwrap();
    assert_eq!(opened.into_vec(), b"token");
}

#[test]
fn a_detached_contact_signature_is_armored() {
    let signature = fixture().crypto.sign_with_user_key("BEGIN:VCARD\r\n").unwrap();
    assert!(signature.starts_with("-----BEGIN PGP SIGNATURE-----"));
}

#[test]
fn signing_needs_the_address_keys() {
    let f = fixture();
    f.crypto.forget_keys();
    assert!(f.crypto.encrypt_body("x", ADDRESS, None).is_err());
    assert!(!f.crypto.has_keys_for(ADDRESS));
}

#[test]
fn proton_signed_modulus_gives_a_verifier() {
    let vectors: serde_json::Value = serde_json::from_str(include_str!("test_vectors.json")).unwrap();
    let modulus = vectors["modulus"].as_str().unwrap();
    let (salt, verifier) = engine().password_verifier("pw", modulus).unwrap();
    assert_eq!(STANDARD.decode(salt).unwrap().len(), 10);
    assert_eq!(STANDARD.decode(verifier).unwrap().len(), 256);
}

#[test]
fn a_forged_modulus_is_refused() {
    let vectors: serde_json::Value = serde_json::from_str(include_str!("test_vectors.json")).unwrap();
    let forged = vectors["modulus"].as_str().unwrap().replacen("y6Tt", "z6Tt", 1);
    assert!(engine().password_verifier("pw", &forged).is_err());
}

#[test]
fn login_proofs_are_well_formed() {
    let vectors: serde_json::Value = serde_json::from_str(include_str!("test_vectors.json")).unwrap();
    let info = AuthInfo {
        version: 4,
        modulus: vectors["modulus"].as_str().unwrap().into(),
        server_ephemeral: vectors["serverEphemeral"].as_str().unwrap().into(),
        salt: vectors["salt"].as_str().unwrap().into(),
    };
    let proof = engine().login_proof("user", "123", &info).unwrap();
    assert_eq!(STANDARD.decode(proof.proof).unwrap().len(), 256);
    assert_eq!(STANDARD.decode(proof.ephemeral).unwrap().len(), 256);
}

fn package_for(f: &Fixture, recipients: &[Recipient], protection: Option<&PasswordProtection>) -> serde_json::Value {
    let body = f.crypto.encrypt_body("<p>x</p>", ADDRESS, None).unwrap();
    let attachment = f.crypto.encrypt_attachment(b"file", ADDRESS).unwrap();
    let uploaded = [Uploaded { id: "A".into(), session_key: attachment.session_key, signed: true }];
    send::build_package(f.crypto.as_ref(), "text/html", &body, recipients, &uploaded, protection).unwrap()
}

#[test]
fn an_internal_recipient_gets_wrapped_keys_and_no_key_in_the_clear() {
    let f = fixture();
    let recipients = [Recipient { email: "b@p.me".into(), public_key: Some(f.public_key.clone()) }];
    let package = package_for(&f, &recipients, None);
    assert_eq!(package["Type"], send::SCHEME_INTERNAL);
    assert_eq!(package["Addresses"]["b@p.me"]["Signature"], 1);
    assert!(package["Addresses"]["b@p.me"]["AttachmentKeyPackets"]["A"].is_string());
    assert!(package.get("BodyKey").is_none());
}

#[test]
fn an_outside_recipient_makes_the_package_carry_the_key() {
    let f = fixture();
    let recipients = [Recipient { email: "x@gmail.com".into(), public_key: None }];
    let package = package_for(&f, &recipients, None);
    assert_eq!(package["Type"], send::SCHEME_CLEAR);
    assert_eq!(package["BodyKey"]["Algorithm"], "aes256");
    assert!(package["AttachmentKeys"]["A"]["Key"].is_string());
}

#[test]
fn a_mixed_send_combines_the_schemes() {
    let f = fixture();
    let recipients = [
        Recipient { email: "b@p.me".into(), public_key: Some(f.public_key.clone()) },
        Recipient { email: "x@gmail.com".into(), public_key: None },
    ];
    assert_eq!(package_for(&f, &recipients, None)["Type"], send::SCHEME_INTERNAL | send::SCHEME_CLEAR);
}

#[test]
fn a_password_recipient_gets_everything_proton_expects() {
    let f = fixture();
    let vectors: serde_json::Value = serde_json::from_str(include_str!("test_vectors.json")).unwrap();
    let protection = PasswordProtection {
        password: "pw".into(),
        hint: "usual".into(),
        modulus_id: "m".into(),
        signed_modulus: vectors["modulus"].as_str().unwrap().into(),
    };
    let recipients = [
        Recipient { email: "x@gmail.com".into(), public_key: None },
        Recipient { email: "y@gmail.com".into(), public_key: None },
    ];
    let package = package_for(&f, &recipients, Some(&protection));
    let entry = &package["Addresses"]["x@gmail.com"];
    assert_eq!(package["Type"], send::SCHEME_ENCRYPTED_OUTSIDE);
    assert!(package.get("BodyKey").is_none());
    assert_eq!(entry["Auth"]["Version"], 4);
    assert_eq!(entry["Auth"]["ModulusID"], "m");
    assert_eq!(entry["PasswordHint"], "usual");
    assert!(entry["EncToken"].as_str().unwrap().starts_with("-----BEGIN PGP MESSAGE-----"));
    assert_ne!(entry["Token"], package["Addresses"]["y@gmail.com"]["Token"]);
    let token = STANDARD.decode(entry["Token"].as_str().unwrap()).unwrap();
    assert_eq!(token.len(), 32);
    assert_ne!(token, [0; 32]);
}

#[test]
fn nobody_to_send_to_is_an_error() {
    let f = fixture();
    let body = f.crypto.encrypt_body("x", ADDRESS, None).unwrap();
    assert!(send::build_package(f.crypto.as_ref(), "text/html", &body, &[], &[], None).is_err());
}

#[cfg(feature = "proofs")]
#[test]
fn a_clear_signature_is_the_standard_format_and_reads_back() {
    let f = fixture();
    let signed = f.crypto.clearsign("From: a@b.c\n\nHello", ADDRESS).unwrap();
    assert!(signed.starts_with("-----BEGIN PGP SIGNED MESSAGE-----"));
    assert!(signed.contains("-----BEGIN PGP SIGNATURE-----"));
    let read = f.crypto.clearsigned_text(&signed, std::slice::from_ref(&f.public_key)).unwrap();
    assert_eq!(read.trim_end(), "From: a@b.c\n\nHello");
}

#[cfg(feature = "proofs")]
#[test]
fn a_clear_signature_holds_only_for_its_text_and_key() {
    let f = fixture();
    let signed = f.crypto.clearsign("Pay 100", ADDRESS).unwrap();
    let changed = signed.replace("Pay 100", "Pay 900");
    assert_eq!(f.crypto.clearsigned_text(&changed, std::slice::from_ref(&f.public_key)), None);
    assert_eq!(f.crypto.clearsigned_text(&signed, &[other_public_key()]), None);
    assert_eq!(f.crypto.clearsigned_text(&signed, &[]), None);
    assert_eq!(f.crypto.clearsigned_text("junk", std::slice::from_ref(&f.public_key)), None);
}

/// Keys and signatures from the tests of Proton's own crate. The subkeys of this key ran out on 2026-01-01.
const EXPIRED_PRIVATE: &str = include_str!("proton_vectors/expired_subkeys_private.asc");
const EXPIRED_PUBLIC: &str = include_str!("proton_vectors/expired_subkeys_public.asc");

/// An engine whose one address key is the one that ran out.
fn with_expired_keys() -> impl Crypto {
    let pgp = new_pgp_provider();
    let key = DecryptedAddressKey {
        id: KeyId::from("expired"),
        flags: KeyFlag::default(),
        primary: true,
        is_v6: false,
        private_key: pgp.private_key_import_unlocked(EXPIRED_PRIVATE, DataEncoding::Armor).unwrap(),
        public_key: pgp.public_key_import(EXPIRED_PUBLIC, DataEncoding::Armor).unwrap(),
    };
    let addresses = vec![AddressKeyring { id: ADDRESS.to_string(), keys: vec![key] }];
    Engine { pgp, srp: new_srp_provider(), keyring: RwLock::new(Keyring { addresses, ..Keyring::default() }) }
}

/// Mail outlives the key it was encrypted to: a key that ran out still opens what came before.
#[test]
fn a_key_that_ran_out_still_opens_old_mail_and_attachments() {
    let pgp = new_pgp_provider();
    let key = pgp.public_key_import(EXPIRED_PUBLIC, DataEncoding::Armor).unwrap();
    let mail = pgp.new_encryptor().with_encryption_key(&key).encrypt_raw("old mail", DataEncoding::Armor).unwrap();
    let crypto = with_expired_keys();
    let opened = crypto.decrypt_message(&String::from_utf8(mail).unwrap(), ADDRESS, &[]).unwrap();
    assert_eq!(opened.data, b"old mail");
    let file = pgp.new_encryptor().with_encryption_key(&key).encrypt("old file").unwrap();
    let opened = crypto.decrypt_attachment(file.as_key_packets(), file.as_data_packet(), ADDRESS).unwrap();
    assert_eq!(opened, b"old file");
}

/// The server decides which keys a recipient has. One that ran out must not make a letter impossible to send.
#[test]
fn a_recipient_whose_key_ran_out_can_still_be_written_to() {
    let f = fixture();
    let body = f.crypto.encrypt_body("hello", ADDRESS, None).unwrap();
    let packets = f.crypto.wrap_for_key(&body.session_key, EXPIRED_PUBLIC).unwrap();
    let recovered = with_expired_keys().session_key(&packets, ADDRESS).unwrap();
    assert_eq!(recovered.key, body.session_key.key);
}

/// A signature says what it was made for. One over a key, over nothing or over a time is no signature of a text, even
/// where its bytes fit.
#[cfg(feature = "proofs")]
#[test]
fn a_signature_made_for_something_else_is_none_of_a_text() {
    let signer = include_str!("proton_vectors/signer_public.asc").to_string();
    for (made_for, signature) in [
        ("nothing", include_str!("proton_vectors/signature_standalone.asc")),
        ("a time", include_str!("proton_vectors/signature_timestamp.asc")),
        ("a key", include_str!("proton_vectors/signature_cert_generic.asc")),
    ] {
        let text = format!("-----BEGIN PGP SIGNED MESSAGE-----\nHash: SHA256\n\nhEVIL DATA\n{signature}");
        assert_eq!(engine().clearsigned_text(&text, std::slice::from_ref(&signer)), None, "made for {made_for}");
    }
}

/// Mail as programs outside Proton make it: GnuPG, through `scripts/pgp-letters.sh`, to address keys of its own,
/// locked with the key secret of Proton's example password as Proton's older address keys are.
pub mod letters {
    use super::*;
    use crate::mime::parse_mime;

    const ECC: &str = "address-ecc";
    const RSA: &str = "address-rsa";

    macro_rules! letter {
        ($name:literal) => {
            include_str!(concat!("pgp_letters/", $name))
        };
    }

    fn address(id: &str, armored: &str) -> AddressInput {
        let key = LockedKey {
            id: KeyId::from(id),
            private_key: ArmoredPrivateKey::from(armored),
            token: None,
            signature: None,
            flags: Some(KeyFlag::default()),
            ..locked_user_key()
        };
        AddressInput { id: id.into(), keys: vec![key] }
    }

    fn opened() -> Arc<dyn Crypto> {
        let crypto = engine();
        unlock(&*crypto);
        crypto
    }

    /// Opens the two address keys GnuPG's letters are encrypted to, `address-ecc` and `address-rsa`.
    pub fn unlock(crypto: &dyn Crypto) {
        let secret = crypto.key_secret(PASSWORD, &[locked_user_key()], &salts()).unwrap();
        let addresses = vec![address(ECC, letter!("address-ecc.asc")), address(RSA, letter!("address-rsa.asc"))];
        crypto.unlock(vec![locked_user_key()], addresses, &secret).unwrap();
    }

    fn read(armored: &str, to: &str, senders: &[&str]) -> Decrypted {
        let senders: Vec<String> = senders.iter().map(|key| (*key).to_string()).collect();
        opened().decrypt_message(armored, to, &senders).unwrap()
    }

    /// The text and the one file every letter but the special ones carries.
    fn holds_the_letter(decrypted: &Decrypted) {
        let parsed = parse_mime(&decrypted.data);
        assert_eq!(parsed.text.as_deref().map(str::trim), Some("A letter from GnuPG."));
        let names: Vec<&str> = parsed.attachments.iter().map(|file| file.name.as_str()).collect();
        assert_eq!(names, ["notes.txt"]);
        assert_eq!(parsed.attachments[0].data, b"Notes for Monday.\r\n");
    }

    #[test]
    fn both_address_keys_open() {
        let crypto = opened();
        assert!(crypto.has_keys_for(ECC) && crypto.has_keys_for(RSA));
    }

    #[test]
    fn a_letter_signed_and_encrypted_by_gnupg_reads_with_its_signature() {
        let decrypted = read(letter!("signed-inside.pgp"), ECC, &[letter!("sender-ecc.pub.asc")]);
        holds_the_letter(&decrypted);
        assert_eq!(decrypted.signature, SignatureStatus::Valid);
    }

    #[test]
    fn an_rsa_address_key_opens_its_letter() {
        let decrypted = read(letter!("rsa-recipient.pgp"), RSA, &[letter!("sender-ecc.pub.asc")]);
        holds_the_letter(&decrypted);
        assert_eq!(decrypted.signature, SignatureStatus::Valid);
    }

    #[test]
    fn rsa_senders_of_either_size_are_checked() {
        for (letter, key) in [
            (letter!("rsa2048.pgp"), letter!("sender-rsa2048.pub.asc")),
            (letter!("rsa4096.pgp"), letter!("sender-rsa4096.pub.asc")),
        ] {
            let decrypted = read(letter, ECC, &[key]);
            holds_the_letter(&decrypted);
            assert_eq!(decrypted.signature, SignatureStatus::Valid);
        }
    }

    #[test]
    fn an_unsigned_letter_says_so() {
        let decrypted = read(letter!("unsigned.pgp"), ECC, &[letter!("sender-ecc.pub.asc")]);
        holds_the_letter(&decrypted);
        assert_eq!(decrypted.signature, SignatureStatus::Unsigned);
    }

    #[test]
    fn with_no_key_of_the_sender_a_signature_stays_unknown() {
        let decrypted = read(letter!("signed-inside.pgp"), ECC, &[]);
        assert_eq!(decrypted.signature, SignatureStatus::Unknown);
    }

    /// As Proton's web client has it: with the sender's keys known, a signature none of them made is not the sender's.
    #[test]
    fn a_letter_signed_by_someone_else_is_not_the_senders() {
        let decrypted = read(letter!("stranger.pgp"), ECC, &[letter!("sender-ecc.pub.asc")]);
        holds_the_letter(&decrypted);
        assert_eq!(decrypted.signature, SignatureStatus::Invalid);
    }

    #[test]
    fn a_signature_by_any_of_the_senders_keys_is_theirs() {
        let senders = [letter!("sender-ecc.pub.asc"), letter!("stranger.pub.asc")];
        assert_eq!(read(letter!("stranger.pgp"), ECC, &senders).signature, SignatureStatus::Valid);
    }

    /// A key that cannot be read is no key of the sender's: the signature is then not checked, not called forged.
    #[test]
    fn with_only_keys_that_cannot_be_read_a_signature_stays_unknown() {
        let decrypted = read(letter!("stranger.pgp"), ECC, &["not a key"]);
        assert_eq!(decrypted.signature, SignatureStatus::Unknown);
    }

    #[test]
    fn a_signature_in_its_own_mime_part_is_checked() {
        let decrypted = read(letter!("multipart-signed.pgp"), ECC, &[]);
        assert_eq!(decrypted.signature, SignatureStatus::Unsigned, "the encrypted message itself is not signed");
        holds_the_letter(&decrypted);
        let signed = parse_mime(&decrypted.data).signed.unwrap();
        let crypto = opened();
        let check = |data: &[u8], senders: &[&str]| {
            let senders: Vec<String> = senders.iter().map(|key| (*key).to_string()).collect();
            crypto.mime_signature(data, &signed.signature, &senders)
        };
        assert_eq!(check(&signed.data, &[letter!("sender-ecc.pub.asc")]), SignatureStatus::Valid);
        assert_eq!(check(&signed.data, &[letter!("stranger.pub.asc")]), SignatureStatus::Invalid);
        assert_eq!(check(&signed.data, &[]), SignatureStatus::Unknown);
        let mut changed = signed.data.clone();
        changed.extend_from_slice(b" ");
        assert_eq!(check(&changed, &[letter!("sender-ecc.pub.asc")]), SignatureStatus::Invalid);
    }

    #[test]
    fn a_letter_signed_while_the_key_held_stays_signed_after_it_ran_out() {
        let decrypted = read(letter!("expired.pgp"), ECC, &[letter!("expired.pub.asc")]);
        holds_the_letter(&decrypted);
        assert_eq!(decrypted.signature, SignatureStatus::Valid);
    }

    #[test]
    fn a_revoked_key_proves_nothing() {
        let decrypted = read(letter!("revoked.pgp"), ECC, &[letter!("revoked.pub.asc")]);
        holds_the_letter(&decrypted);
        assert_ne!(decrypted.signature, SignatureStatus::Valid);
    }

    #[test]
    fn a_public_key_sent_along_is_a_file_of_its_own() {
        let decrypted = read(letter!("attached-key.pgp"), ECC, &[letter!("sender-ecc.pub.asc")]);
        let parsed = parse_mime(&decrypted.data);
        assert_eq!(parsed.text.as_deref().map(str::trim), Some("A letter from GnuPG."));
        let key = parsed.attachments.iter().find(|file| file.name == "ecc.asc").expect("the key as a file");
        assert_eq!(key.mime, "application/pgp-keys");
        assert!(key.data.starts_with(b"-----BEGIN PGP PUBLIC KEY BLOCK-----"));
    }

    #[test]
    fn inline_pgp_arrives_whole_inside_the_servers_encryption() {
        for inline in [letter!("inline-encrypted.txt"), letter!("inline-signed.txt")] {
            let crypto = opened();
            let wrapped = crypto.encrypt_body(inline, ECC, None).unwrap().armored;
            let decrypted = crypto.decrypt_message(&wrapped, ECC, &[]).unwrap();
            // Text is sealed with its lines ended by CRLF, as OpenPGP asks of text: only the ends of lines may differ.
            let lines = |text: &str| text.replace("\r\n", "\n");
            assert_eq!(lines(&String::from_utf8(decrypted.data).unwrap()), lines(inline));
        }
    }
}
