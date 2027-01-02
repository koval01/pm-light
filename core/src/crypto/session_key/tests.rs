use super::*;
use proton_crypto_account::proton_crypto::new_pgp_provider;

#[test]
fn a_key_comes_back_as_it_left_under_its_own_name() {
    let pgp = new_pgp_provider();
    for (algorithm, name, length) in [(Algorithm::Aes128, "aes128", 16), (Algorithm::Aes256, "aes256", 32)] {
        let made = RawSessionKey { key: vec![7; length].into(), algorithm };
        let back = RawSessionKey::export(&pgp, &made.import(&pgp).unwrap()).unwrap();
        assert_eq!((&back.key, back.algorithm), (&made.key, algorithm));
        assert_eq!(algorithm.name(), name);
    }
}

/// Called AES-256, as it once was, such a key went on to people who could open nothing with it.
#[test]
fn a_key_of_an_algorithm_without_a_name_is_refused() {
    let pgp = new_pgp_provider();
    let nameless = pgp.session_key_import([7; 32], SessionKeyAlgorithm::Unknown).unwrap();
    assert!(RawSessionKey::export(&pgp, &nameless).is_err());
}
