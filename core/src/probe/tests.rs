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
