use super::*;
use crate::transparency::logs::tests::logs;
use rustls::pki_types::{CertificateDer, pem::PemObject};

const CHAIN: &[u8] = include_bytes!("../samples/epoch-6500.pem");
/// When the first of the two logs signed it, one second before the other.
const LOGGED: u64 = 1_785_143_467;

/// The certificate, and the key of the authority that issued it.
fn sample() -> (CertificateDer<'static>, Vec<u8>) {
    let mut chain = CertificateDer::pem_slice_iter(CHAIN).map(Result::unwrap);
    let own = chain.next().unwrap();
    let issuer = chain.next().unwrap();
    let issuer = webpki::EndEntityCert::try_from(&issuer).unwrap();
    (own, issuer.subject_public_key_info().as_ref().to_vec())
}

fn read(certificate: &[u8]) -> X509Certificate<'_> {
    X509Certificate::from_der(certificate).unwrap().1
}

#[test]
fn a_logs_signature_holds_from_its_own_second_on() {
    let (own, issuer) = sample();
    assert_eq!(check(&read(&own), &issuer, LOGGED, &logs()), Ok(()));
    assert_eq!(check(&read(&own), &issuer, LOGGED - 1, &logs()), Err(Fault::Logs));
}

#[test]
fn a_signature_for_another_authority_or_from_no_known_log_is_refused() {
    let (own, issuer) = sample();
    assert_eq!(check(&read(&own), b"another key", LOGGED + 60, &logs()), Err(Fault::Logs));
    assert_eq!(check(&read(&own), &issuer, LOGGED + 60, &Logs::default()), Err(Fault::Logs));
}

#[test]
fn a_changed_certificate_is_refused() {
    let (own, issuer) = sample();
    let name = b"epoch.6500";
    let at = own.windows(name.len()).position(|part| part == name).unwrap();
    let mut changed = own.to_vec();
    changed[at] = b'E';
    assert_eq!(check(&read(&changed), &issuer, LOGGED + 60, &logs()), Err(Fault::Logs));
}

/// An authority's own certificate was shown to no log.
#[test]
fn a_certificate_without_signatures_is_refused() {
    let (_, issuer) = sample();
    let authority = CertificateDer::pem_slice_iter(CHAIN).nth(1).unwrap().unwrap();
    assert_eq!(check(&read(&authority), &issuer, LOGGED + 60, &logs()), Err(Fault::Logs));
}

#[test]
fn only_the_logs_extension_is_taken_out() {
    let (own, _) = sample();
    let certificate = read(&own);
    let body = without_logs(certificate.tbs_certificate.as_ref()).unwrap();
    let (_, whole) = Any::from_der(&body).unwrap();
    let (last, _) = pieces(whole.data).unwrap().pop().unwrap();
    let (_, list) = Any::from_der(last.data).unwrap();
    let left: Vec<_> = pieces(list.data).unwrap().into_iter().map(|(_, raw)| raw).collect();
    assert_eq!(left.len(), certificate.extensions().len() - 1);
    assert!(!left.iter().any(|raw| raw.windows(LOGS_EXTENSION.len()).any(|part| part == LOGS_EXTENSION)));
}

#[test]
fn a_length_is_written_in_its_shortest_form() {
    for (length, head) in [
        (0, vec![SEQUENCE, 0]),
        (0x7f, vec![SEQUENCE, 0x7f]),
        (0x80, vec![SEQUENCE, 0x81, 0x80]),
        (0xff, vec![SEQUENCE, 0x81, 0xff]),
        (0x100, vec![SEQUENCE, 0x82, 1, 0]),
    ] {
        let element = wrapped(SEQUENCE, &vec![7; length]).unwrap();
        assert_eq!(element.strip_prefix(head.as_slice()), Some(vec![7; length].as_slice()));
    }
}

#[test]
fn a_body_that_is_not_der_is_refused() {
    for bad in [&[] as &[u8], &[SEQUENCE], &[SEQUENCE, 5, 1], &[SEQUENCE, 2, 0xa3, 5], &[SEQUENCE, 2, 0xa3, 0]] {
        assert_eq!(without_logs(bad), None);
    }
}
