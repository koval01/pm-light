use super::*;
use std::io;

const SECRET: &str = "secret.example";

#[derive(Debug)]
struct Wrapped(Box<dyn StdError + Send + Sync>);

impl std::fmt::Display for Wrapped {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(SECRET)
    }
}

impl StdError for Wrapped {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        Some(&*self.0)
    }
}

#[test]
fn a_cause_is_found_however_deep() {
    let tls = rustls::Error::InvalidCertificate(CertificateError::UnknownIssuer);
    let error = Wrapped(Box::new(Wrapped(Box::new(io::Error::new(io::ErrorKind::InvalidData, tls)))));
    assert_eq!(failure(&error), "I/O InvalidData, TLS: the certificate is refused, its issuer is not trusted");
}

#[test]
fn the_system_s_code_is_kept() {
    let words = failure(&io::Error::from_raw_os_error(1));
    assert!(words.ends_with("(system code 1)"), "{words}");
    assert_eq!(failure(&io::Error::from(io::ErrorKind::ConnectionReset)), "I/O ConnectionReset");
}

#[test]
fn a_text_never_gets_in() {
    let errors: [Box<dyn StdError + Send + Sync>; 6] = [
        Box::new(Wrapped(Box::new(Error::Network(SECRET.to_string())))),
        Box::new(Error::InvalidAddress(SECRET.to_string())),
        Box::new(Error::Other(SECRET.to_string())),
        Box::new(io::Error::other(SECRET)),
        Box::new(rustls::Error::General(SECRET.to_string())),
        Box::new(rustls::Error::InvalidCertificate(CertificateError::NotValidForNameContext {
            expected: rustls::pki_types::ServerName::try_from(SECRET).unwrap(),
            presented: vec![SECRET.to_string()],
        })),
    ];
    for error in errors {
        let words = failure(&*error);
        assert!(!words.contains(SECRET) && !words.is_empty(), "{words}");
    }
}

#[test]
fn each_tls_failure_has_words_of_its_own() {
    let errors = [
        rustls::Error::InvalidCertificate(CertificateError::UnknownIssuer),
        rustls::Error::InvalidCertificate(CertificateError::Expired),
        rustls::Error::InvalidCertificate(CertificateError::NotValidYet),
        rustls::Error::InvalidCertificate(CertificateError::NotValidForName),
        rustls::Error::InvalidCertificate(CertificateError::BadSignature),
        rustls::Error::InvalidCertificate(CertificateError::Revoked),
        rustls::Error::InvalidCertificate(CertificateError::BadEncoding),
        rustls::Error::AlertReceived(rustls::AlertDescription::HandshakeFailure),
        rustls::Error::AlertReceived(rustls::AlertDescription::UnrecognisedName),
        rustls::Error::InvalidMessage(rustls::InvalidMessage::InvalidContentType),
        rustls::Error::DecryptError,
        rustls::Error::NoApplicationProtocol,
        rustls::Error::General("another".to_string()),
    ];
    let words: std::collections::HashSet<String> = errors.iter().map(tls_word).collect();
    assert_eq!(words.len(), errors.len(), "{words:?}");
}

#[tokio::test]
async fn a_closed_port_is_told_as_one() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    drop(listener);
    let http = reqwest::Client::builder().no_proxy().build().unwrap();
    let error = http.get(format!("http://{address}/{SECRET}")).send().await.unwrap_err();
    let words = failure(&error);
    assert!(words.starts_with("connecting, I/O ConnectionRefused (system code"), "{words}");
    assert!(!words.contains(SECRET));
}

#[test]
fn a_cause_wrapped_twice_is_said_once() {
    let inner = io::Error::from(io::ErrorKind::ConnectionReset);
    let outer = io::Error::new(io::ErrorKind::ConnectionReset, Wrapped(Box::new(inner)));
    assert_eq!(failure(&outer), "I/O ConnectionReset");
}

/// Through the real HTTP client and the real resolver, whose error comes wrapped by both.
#[tokio::test]
async fn a_name_not_found_is_told_from_a_failed_connection() {
    let dns = crate::dns::Dns::new(&crate::dns::server::Server::System).unwrap();
    let http = reqwest::Client::builder().no_proxy().dns_resolver(std::sync::Arc::new(dns)).build().unwrap();
    // A label over 63 bytes is no name at all: nothing is asked of anyone.
    let error = http.get(format!("http://{}.example/", "a".repeat(80))).send().await.unwrap_err();
    let words = failure(&error);
    assert!(words.starts_with("connecting, looking the name up ("), "{words}");
}

/// A server on this machine that does `act` with each connection, after reading what was sent.
fn server(act: impl Fn(std::net::TcpStream) + Send + 'static) -> String {
    use std::io::Read;
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let _ = stream.read(&mut [0; 4096]);
            act(stream);
        }
    });
    base
}

/// A server that connects and then says nothing is waited for, not connected to: the two mean different networks.
#[tokio::test]
async fn silence_after_connecting_is_told_from_a_failed_connection() {
    let held = parking_lot::Mutex::new(Vec::new());
    let base = server(move |stream| held.lock().push(stream));
    let http = reqwest::Client::builder().no_proxy().timeout(std::time::Duration::from_millis(300)).build().unwrap();
    let words = failure(&http.get(format!("{base}/{SECRET}")).send().await.unwrap_err());
    assert!(words.starts_with("timed out waiting"), "{words}");
    assert!(!words.contains(SECRET));
}

/// An answer cut off in the middle is a failure while reading, after the request went through.
#[tokio::test]
async fn an_answer_cut_short_is_told_as_one() {
    use std::io::Write;
    let base = server(|mut stream| {
        let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 1000\r\n\r\nshort");
    });
    let http = reqwest::Client::builder().no_proxy().build().unwrap();
    let response = http.get(&base).send().await.unwrap();
    let words = failure(&response.bytes().await.unwrap_err());
    assert!(words.starts_with("reading the answer"), "{words}");
}

/// A redirect refused by the client is named, so that a page sending the app elsewhere is not taken for silence.
#[tokio::test]
async fn a_refused_redirect_is_named() {
    use std::io::Write;
    let base = server(|mut stream| {
        let _ = stream.write_all(b"HTTP/1.1 302 Found\r\nLocation: /elsewhere\r\nContent-Length: 0\r\n\r\n");
    });
    let http = reqwest::Client::builder().no_proxy().redirect(reqwest::redirect::Policy::limited(0)).build().unwrap();
    let words = failure(&http.get(&base).send().await.unwrap_err());
    assert!(words.starts_with("a redirect"), "{words}");
}

/// Every way TLS can fail that the journal tells apart has words of its own, and none says another's.
#[test]
fn the_rarer_tls_failures_have_words_of_their_own() {
    let rarer = [
        rustls::Error::PeerIncompatible(rustls::PeerIncompatible::NoCipherSuitesInCommon),
        rustls::Error::PeerMisbehaved(rustls::PeerMisbehaved::IllegalHelloRetryRequestWithEmptyCookie),
        rustls::Error::InappropriateMessage {
            expect_types: vec![rustls::ContentType::Handshake],
            got_type: rustls::ContentType::ApplicationData,
        },
        rustls::Error::General("the server's key is not one of Proton's".to_string()),
        rustls::Error::InvalidCertificate(CertificateError::UnhandledCriticalExtension),
    ];
    let expected = [
        "TLS: no version or cipher in common",
        "TLS: the other side broke the protocol",
        "TLS: a message out of place",
        "TLS: the key is not one of Proton's",
        "TLS: the certificate is refused, for another reason",
    ];
    for (error, words) in rarer.iter().zip(expected) {
        assert_eq!(tls_word(error), words);
    }
}

/// An error with no cause the journal knows is said to be one, never left empty.
#[test]
fn an_unknown_cause_is_said_to_be_one() {
    #[derive(Debug)]
    struct Unknown;
    impl std::fmt::Display for Unknown {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str(SECRET)
        }
    }
    impl StdError for Unknown {}
    assert_eq!(failure(&Unknown), "no known cause");
}
