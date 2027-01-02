//! Which of an account's keys open, and which one is called primary.

use super::*;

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
