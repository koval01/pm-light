//! Ways in for the fuzz targets (fuzz/) to code that reads what a stranger sends but is not public. Built only with
//! the `fuzzing` feature, which nothing but the fuzz workspace turns on.

/// A DNS answer, from a server over HTTPS or plain DNS, or from someone answering in its place.
pub fn dns_answer(bytes: &[u8]) {
    crate::dns::read_for_fuzzing(bytes);
}

/// What another program on this machine sends to a door to Tor: the one of the app's own clients, or of Proton's page.
pub fn tor_door(bytes: &[u8], of_the_page: bool) {
    crate::tor::door_for_fuzzing(bytes, of_the_page);
}

/// OpenPGP packets without armor: what an encrypted mail holds once it is opened, a key and a signature.
pub fn pgp_packets(bytes: &[u8]) {
    crate::crypto::signature::read_for_fuzzing(bytes);
}

/// What Key Transparency reads: the state of Proton's tree, a proof from it and the certificate of its root.
pub fn transparency(bytes: &[u8]) {
    crate::transparency::read_for_fuzzing(bytes);
}
