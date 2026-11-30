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
