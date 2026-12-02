use super::*;
use std::{io::Write, net::TcpListener, thread};

const QUICK: Duration = Duration::from_millis(300);
const HOST: &str = "dns.quad9.net";

fn target(place: SocketAddr) -> Target {
    Target {
        label: "Quad9",
        host: Some(HOST.to_string()),
        places: vec![place],
        tls: Some(crate::tls::dns_config(crate::tls::QUAD9_ROOTS).unwrap()),
        named: true,
    }
}

/// A server that does one thing to each connection.
fn server(act: impl Fn(TcpStream) + Send + 'static) -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let place = listener.local_addr().unwrap();
    thread::spawn(move || listener.incoming().flatten().for_each(act));
    place
}

fn line(place: SocketAddr) -> String {
    look(&target(place), QUICK).concat()
}

#[test]
fn a_closed_address_fails_at_tcp() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let place = listener.local_addr().unwrap();
    drop(listener);
    // Windows knocks at a closed port for some two seconds before it says so: the step the app gives is enough.
    let line = look(&target(place), STEP).concat();
    assert!(line.contains(&place.to_string()) && line.contains("TCP failed") && line.contains("Refused"), "{line}");
}

#[test]
fn a_connection_cut_at_tls_is_told_from_a_closed_address() {
    let line = line(server(|mut stream| {
        // The greeting is read first, as by a firewall that looks for the server's name in it.
        let _ = std::io::Read::read(&mut stream, &mut [0; 4096]);
    }));
    assert!(line.contains("TCP connected") && line.contains("closed by the other side"), "{line}");
}

#[test]
fn silence_after_tcp_ends_in_time() {
    let started = Instant::now();
    let held = Mutex::new(Vec::new());
    let line = line(server(move |stream| held.lock().push(stream)));
    assert!(line.contains("TLS got no answer") || line.contains("took too long"), "{line}");
    assert!(started.elapsed() < QUICK * 10);
}

/// A byte of a record at a time, for ever.
#[test]
fn a_slow_server_ends_in_time() {
    let started = Instant::now();
    let line = line(server(|mut stream| {
        let _ = stream.write_all(&[22, 3, 3, 64, 0]);
        while stream.write_all(&[0]).is_ok() {
            thread::sleep(Duration::from_millis(10));
        }
    }));
    assert!(line.contains("TLS took too long") || line.contains("TLS got no answer"), "{line}");
    assert!(started.elapsed() < QUICK * 10);
}

#[test]
fn a_block_page_is_not_tls() {
    let line = line(server(|mut stream| {
        let _ = std::io::Read::read(&mut stream, &mut [0; 4096]);
        let _ = stream.write_all(b"HTTP/1.1 403 Forbidden\r\n\r\nsecret.example");
        thread::sleep(QUICK);
    }));
    assert!(line.contains("what came is not TLS") && !line.contains("secret"), "{line}");
}

#[test]
fn someone_in_the_middle_is_told_by_the_certificate() {
    let (place, reached) = crate::test_server::false_server(HOST);
    let line = line(place);
    assert!(line.contains("its issuer is not trusted"), "{line}");
    assert!(!reached.load(std::sync::atomic::Ordering::Relaxed), "something was sent");
}

#[test]
fn the_person_s_own_server_is_not_named() {
    let place = server(drop);
    let own = Target { label: "the person's own server", host: None, tls: None, named: false, ..target(place) };
    let line = look(&own, QUICK).concat();
    assert!(!line.contains("127.0.0.1") && !line.contains(&place.port().to_string()), "{line}");
    assert!(line.contains("address 1 (IPv4): TCP connected"), "{line}");
}

#[test]
fn no_more_places_than_needed_are_knocked_at() {
    let place = server(drop);
    let many = Target { places: vec![place; 9], host: None, tls: None, ..target(place) };
    assert_eq!(look(&many, QUICK).len(), MOST);
    let none = Target { places: Vec::new(), ..target(place) };
    assert!(look(&none, QUICK).concat().contains("no address"));
}

#[test]
fn one_of_a_kind_in_five_minutes() {
    let (mut last, now) = (Vec::new(), Instant::now());
    assert!(take_turn(&mut last, "a", now) && take_turn(&mut last, "b", now));
    assert!(!take_turn(&mut last, "a", now + APART.saturating_sub(Duration::from_secs(1))));
    assert!(take_turn(&mut last, "a", now + APART) && !take_turn(&mut last, "a", now + APART));
}

/// A TLS server on this machine with a certificate made for `HOST`, and a client that trusts only that certificate.
fn real_tls() -> (SocketAddr, ClientConfig) {
    let made = rcgen::generate_simple_self_signed(vec![HOST.to_string()]).unwrap();
    let certificate = made.cert.der().clone();
    let key = rustls::pki_types::PrivateKeyDer::try_from(made.signing_key.serialize_der()).unwrap();
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let server_config = Arc::new(
        rustls::ServerConfig::builder_with_provider(provider.clone())
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(vec![certificate.clone()], key)
            .unwrap(),
    );
    let place = server(move |mut stream| {
        let mut session = rustls::ServerConnection::new(server_config.clone()).unwrap();
        let _ = session.complete_io(&mut stream);
    });
    let mut roots = rustls::RootCertStore::empty();
    roots.add(certificate).unwrap();
    let client = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_root_certificates(roots)
        .with_no_client_auth();
    (place, client)
}

/// A server that completes the handshake is told as reached, with the version agreed on: the step that worked is said
/// as plainly as the one that failed.
#[test]
fn a_whole_handshake_is_told_with_its_version() {
    let (place, client) = real_tls();
    let line = look(&Target { tls: Some(client), ..target(place) }, STEP).concat();
    assert!(line.contains("TCP connected") && line.contains("TLS agreed on TLSv1_3"), "{line}");
}

/// The same server, under a certificate the client does not trust: someone in the middle, not a lost connection.
#[test]
fn a_certificate_from_another_issuer_is_told_as_one() {
    let (place, _) = real_tls();
    let line = look(&target(place), STEP).concat();
    assert!(line.contains("TCP connected") && line.contains("its issuer is not trusted"), "{line}");
}

/// A name TLS cannot carry is said so, and nothing is sent.
#[test]
fn a_name_tls_cannot_carry_is_said_so() {
    let (place, client) = real_tls();
    let odd = Target { host: Some("no such name".to_string()), tls: Some(client), ..target(place) };
    let line = look(&odd, QUICK).concat();
    assert!(line.contains("the name is not one TLS knows"), "{line}");
}
