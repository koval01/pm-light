use super::*;

fn silent() -> Error {
    Error::Network("x".to_string())
}

#[test]
fn quad9_tells_a_silent_proton_from_a_silent_network() {
    assert_eq!(code_of(false, &Ok(())), ERROR_NETWORK);
    assert_eq!(code_of(false, &Err(silent())), ERROR_NO_DNS);
    assert_eq!(code_of(false, &Err(Error::Other("x".to_string()))), ERROR_NO_DNS);
}

#[test]
fn a_false_quad9_is_a_failed_security_check() {
    assert_eq!(code_of(false, &Err(Error::Untrusted)), ERROR_UNTRUSTED);
}

#[test]
fn under_tor_the_words_are_tor_s_whatever_quad9_would_say() {
    for quad9 in [Ok(()), Err(silent()), Err(Error::Untrusted)] {
        assert_eq!(code_of(true, &quad9), ERROR_NO_TOR);
    }
}

#[test]
fn only_silence_is_looked_into() {
    for error in [Error::WrongPassword, Error::Untrusted, Error::Cancelled, Error::Other("x".to_string())] {
        assert!(!is_silence(&error), "{}", error.kind());
    }
    assert!(is_silence(&silent()));
}
