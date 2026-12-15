use super::*;

#[test]
fn proton_is_asked_for_http2_first() {
    let config = pinned_config(PROTON_PINS).unwrap();
    assert_eq!(config.alpn_protocols.first().map(Vec::as_slice), Some(&b"h2"[..]));
}

/// What `mail-api.proton.me` presented when the pins were checked. Public, like any certificate.
const LEAF: &str = include_str!("../test_leaf.pem");

fn leaf() -> CertificateDer<'static> {
    let body: String = LEAF.lines().filter(|line| !line.starts_with("-----")).collect();
    CertificateDer::from(STANDARD.decode(body).unwrap())
}

#[test]
fn hashes_the_key_as_proton_publishes_it() {
    assert_eq!(pin_of(&leaf()).as_deref(), Some(PROTON_PINS[0]));
}

#[test]
fn junk_has_no_pin() {
    assert_eq!(pin_of(&CertificateDer::from(vec![1, 2, 3])), None);
}

/// A certificate authority the client trusts, but that is not Proton: one that was hacked, or
/// made to obey. It issues a perfectly valid certificate for Proton's own name.
fn rogue_authority(host: &str) -> (RootCertStore, CertificateDer<'static>) {
    let mut authority = rcgen::CertificateParams::new(Vec::new()).unwrap();
    authority.is_ca = rcgen::IsCa::Ca(rcgen::BasicConstraints::Unconstrained);
    let authority = rcgen::CertifiedIssuer::self_signed(authority, rcgen::KeyPair::generate().unwrap()).unwrap();
    let params = rcgen::CertificateParams::new(vec![host.to_string()]).unwrap();
    let leaf = params.signed_by(&rcgen::KeyPair::generate().unwrap(), &authority).unwrap();
    let mut roots = RootCertStore::empty();
    roots.add(authority.der().clone()).unwrap();
    (roots, leaf.der().clone())
}

fn verify(verifier: &Pinned, leaf: &CertificateDer<'static>, host: &'static str) -> Result<ServerCertVerified, Error> {
    let name = ServerName::try_from(host).unwrap();
    verifier.verify_server_cert(leaf, &[], &name, &[], UnixTime::now())
}

/// A root, an issuer under it, and a server's certificate from the issuer, as Proton's onion site has.
fn chain(host: &str) -> (RootCertStore, CertificateDer<'static>, CertificateDer<'static>) {
    let mut root = rcgen::CertificateParams::new(Vec::new()).unwrap();
    root.is_ca = rcgen::IsCa::Ca(rcgen::BasicConstraints::Unconstrained);
    let root = rcgen::CertifiedIssuer::self_signed(root, rcgen::KeyPair::generate().unwrap()).unwrap();
    let mut issuer = rcgen::CertificateParams::new(Vec::new()).unwrap();
    issuer.is_ca = rcgen::IsCa::Ca(rcgen::BasicConstraints::Unconstrained);
    let issuer = rcgen::CertifiedIssuer::signed_by(issuer, rcgen::KeyPair::generate().unwrap(), &root).unwrap();
    let leaf = rcgen::CertificateParams::new(vec![host.to_string()]).unwrap();
    let leaf = leaf.signed_by(&rcgen::KeyPair::generate().unwrap(), &issuer).unwrap();
    let mut roots = RootCertStore::empty();
    roots.add(root.der().clone()).unwrap();
    (roots, leaf.der().clone(), issuer.der().clone())
}

#[test]
fn the_onion_site_may_match_by_its_issuer_and_nothing_else_may() {
    let host = "mail-api.example.onion";
    let (roots, leaf, issuer) = chain(host);
    let pin = pin_of(&issuer).unwrap();
    let pins = [pin.as_str()];
    let name = ServerName::try_from(host).unwrap();
    let onion = pinned_verifier(&pins, true, roots.clone()).unwrap();
    assert!(onion.verify_server_cert(&leaf, std::slice::from_ref(&issuer), &name, &[], UnixTime::now()).is_ok());
    let proton = pinned_verifier(&pins, false, roots).unwrap();
    assert!(proton.verify_server_cert(&leaf, &[issuer], &name, &[], UnixTime::now()).is_err());
}

/// The issuer's certificate is public: anyone may send it along with one that another authority signed.
#[test]
fn an_issuer_that_did_not_sign_the_certificate_proves_nothing() {
    let host = "mail-api.example.onion";
    let (_, _, issuer) = chain(host);
    let (roots, leaf) = rogue_authority(host);
    let pin = pin_of(&issuer).unwrap();
    let pins = [pin.as_str()];
    let onion = pinned_verifier(&pins, true, roots).unwrap();
    let name = ServerName::try_from(host).unwrap();
    let refused = onion.verify_server_cert(&leaf, &[issuer], &name, &[], UnixTime::now()).unwrap_err();
    assert!(is_wrong_key(&refused), "{refused:?}");
}

#[test]
fn a_root_is_known_by_its_key_and_not_by_its_name() {
    assert!(pinned_roots(&["DigiCert Global Root G2", "GTS Root R1"]).is_empty());
    for root in &pinned_roots(QUAD9_ROOTS).roots {
        assert!(String::from_utf8_lossy(root.subject.as_ref()).contains("DigiCert"), "another company's root");
    }
    assert_eq!(pin_of_root(&vec![0; 0x1_0000]), None);
}

/// A root's key is hashed inside the DER sequence a certificate wraps it in, whose length takes one, two or three
/// bytes: each is written out here by hand.
#[test]
fn a_roots_key_is_hashed_with_the_header_of_its_length() {
    let headers: [(usize, &[u8]); 5] = [
        (0x7f, &[0x30, 0x7f]),
        (0x80, &[0x30, 0x81, 0x80]),
        (0xff, &[0x30, 0x81, 0xff]),
        (0x100, &[0x30, 0x82, 0x01, 0x00]),
        (0xffff, &[0x30, 0x82, 0xff, 0xff]),
    ];
    for (length, header) in headers {
        let key = vec![7_u8; length];
        let expected = STANDARD.encode(Sha256::digest([header, key.as_slice()].concat()));
        assert_eq!(pin_of_root(&key), Some(expected), "a key of {length} bytes");
    }
}

#[test]
fn the_onion_pins_are_its_key_and_its_issuers() {
    assert_eq!(ONION_PINS.len(), 2);
    assert!(onion_config().is_ok());
}

#[test]
fn a_certificate_from_a_trusted_authority_is_still_refused_without_the_key() {
    let (roots, leaf) = rogue_authority("mail-api.proton.me");
    let verifier = pinned_verifier(PROTON_PINS, false, roots).unwrap();
    let refused = verify(&verifier, &leaf, "mail-api.proton.me").unwrap_err();
    assert!(matches!(refused, Error::General(text) if text == UNTRUSTED_KEY));
}

#[test]
fn that_refusal_comes_from_the_key_and_not_from_the_chain() {
    let (roots, leaf) = rogue_authority("mail-api.proton.me");
    let pin = pin_of(&leaf).unwrap();
    let pins = [pin.as_str()];
    let verifier = pinned_verifier(&pins, false, roots).unwrap();
    assert!(verify(&verifier, &leaf, "mail-api.proton.me").is_ok());
}

#[test]
fn the_right_key_on_the_wrong_name_is_refused_too() {
    let (roots, leaf) = rogue_authority("evil.example");
    let pin = pin_of(&leaf).unwrap();
    let pins = [pin.as_str()];
    let verifier = pinned_verifier(&pins, false, roots).unwrap();
    assert!(verify(&verifier, &leaf, "mail-api.proton.me").is_err());
}

/// A server that will only speak TLS 1.2, as one forcing a downgrade would.
#[test]
fn both_connections_refuse_anything_older_than_tls13() {
    let key = rcgen::KeyPair::generate().unwrap();
    let params = rcgen::CertificateParams::new(vec!["mail-api.proton.me".to_string()]).unwrap();
    let certificate = params.self_signed(&key).unwrap();
    let private = rustls::pki_types::PrivateKeyDer::try_from(key.serialize_der()).unwrap();
    let old = rustls::ServerConfig::builder_with_provider(provider())
        .with_protocol_versions(&[&rustls::version::TLS12])
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![certificate.der().clone()], private)
        .unwrap();
    for config in [pinned_config(PROTON_PINS).unwrap(), dns_config(QUAD9_ROOTS).unwrap()] {
        let name = ServerName::try_from("mail-api.proton.me").unwrap();
        let mut client = rustls::ClientConnection::new(Arc::new(config), name).unwrap();
        let mut server = rustls::ServerConnection::new(Arc::new(old.clone())).unwrap();
        let mut hello = Vec::new();
        client.write_tls(&mut hello).unwrap();
        server.read_tls(&mut hello.as_slice()).unwrap();
        assert!(matches!(server.process_new_packets(), Err(Error::PeerIncompatible(_))));
    }
}

#[test]
fn dns_services_may_chain_only_to_the_pinned_roots() {
    for roots in [QUAD9_ROOTS, CLOUDFLARE_ROOTS, GOOGLE_ROOTS, OPENDNS_ROOTS] {
        assert_eq!(pinned_roots(roots).len(), roots.len());
    }
    assert!(pinned_roots(&[]).is_empty());
}

#[test]
fn a_refused_certificate_is_told_from_a_lost_connection() {
    let refused = Error::General(UNTRUSTED_KEY.to_string());
    assert!(is_refused_certificate(&refused));
    let wrapped = std::io::Error::other(Error::InvalidCertificate(rustls::CertificateError::Expired));
    assert!(is_refused_certificate(&wrapped));
    let lost = std::io::Error::from(std::io::ErrorKind::ConnectionReset);
    assert!(!is_refused_certificate(&lost));
    assert!(!is_refused_certificate(&Error::General("something else".to_string())));
}

fn client(pins: &'static [&'static str]) -> reqwest::Client {
    reqwest::Client::builder().use_preconfigured_tls(pinned_config(pins).unwrap()).build().unwrap()
}

/// Reaches Proton, so it is not part of the sandboxed run. See "Attacks" in docs/DEVELOPMENT.md.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "reaches Proton"]
async fn live_the_pins_accept_proton_and_refuse_anything_else() {
    let url = "https://mail-api.proton.me/tests/ping";
    assert!(client(PROTON_PINS).get(url).send().await.is_ok());
    assert!(client(&["AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA="]).get(url).send().await.is_err());
}

/// What the app says first on a connection, read as a server would: the post-quantum share has to be in it.
#[test]
fn every_connection_offers_the_post_quantum_exchange_first() {
    use rustls::NamedGroup::X25519MLKEM768;
    let configs = [
        pinned_config(PROTON_PINS).unwrap(),
        onion_config().unwrap(),
        dns_config(QUAD9_ROOTS).unwrap(),
        own_dns_config().unwrap(),
    ];
    for config in configs {
        assert_eq!(config.crypto_provider().kx_groups[0].name(), X25519MLKEM768);
        let name = ServerName::try_from("mail-api.proton.me").unwrap();
        let mut hello = Vec::new();
        rustls::ClientConnection::new(Arc::new(config), name).unwrap().write_tls(&mut hello).unwrap();
        // The share of ML-KEM alone is 1184 bytes.
        assert!(hello.len() > 1184, "{}", hello.len());
    }
}

#[test]
#[ignore = "reaches Proton"]
fn live_proton_agrees_to_the_post_quantum_exchange() {
    let name = ServerName::try_from("mail-api.proton.me").unwrap();
    let mut session = rustls::ClientConnection::new(Arc::new(pinned_config(PROTON_PINS).unwrap()), name).unwrap();
    let mut stream = std::net::TcpStream::connect("mail-api.proton.me:443").unwrap();
    while session.is_handshaking() {
        session.complete_io(&mut stream).unwrap();
    }
    assert_eq!(session.negotiated_key_exchange_group().unwrap().name(), rustls::NamedGroup::X25519MLKEM768);
}
