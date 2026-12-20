//! Ways in for the fuzz targets (fuzz/) to code that reads what a stranger sends but is not public. Built only with
//! the `fuzzing` feature, which nothing but the fuzz workspace turns on.

/// A DNS answer, from a server over HTTPS or plain DNS, or from someone answering in its place.
pub fn dns_answer(bytes: &[u8]) {
    crate::dns::read_for_fuzzing(bytes);
}

/// What another program on this machine sends to the door to Tor.
pub fn tor_door(bytes: &[u8], with_passwords: bool) {
    crate::tor::door_for_fuzzing(bytes, with_passwords);
}

/// OpenPGP packets without armor: what an encrypted mail holds once it is opened, a key and a signature.
pub fn pgp_packets(bytes: &[u8]) {
    crate::crypto::signature::read_for_fuzzing(bytes);
}
