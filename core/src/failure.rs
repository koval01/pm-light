//! Why a connection failed, in words the journal may keep.
//!
//! Where it stopped, the system's code and the kind of TLS
//! failure. Never the text of an error: that can hold a name, an address or what a stranger's server said.

use crate::{error::Error, tls};
use rustls::CertificateError;
use std::error::Error as StdError;

/// The whole chain of causes, outermost first, each once.
pub fn failure(error: &(dyn StdError + 'static)) -> String {
    let mut words: Vec<String> = Vec::new();
    let mut current = Some(error);
    while let Some(error) = current {
        if let Some(word) = word_of(error)
            && !words.contains(&word)
        {
            words.push(word);
        }
        let inner = error.downcast_ref::<std::io::Error>().and_then(std::io::Error::get_ref);
        current = inner.map_or_else(|| error.source(), |inner| Some(inner as &(dyn StdError + 'static)));
    }
    if words.is_empty() { "no known cause".to_string() } else { words.join(", ") }
}

fn word_of(error: &(dyn StdError + 'static)) -> Option<String> {
    if let Some(error) = error.downcast_ref::<reqwest::Error>() {
        return Some(stage_of(error).to_string());
    }
    if let Some(error) = error.downcast_ref::<rustls::Error>() {
        return Some(tls_word(error));
    }
    if let Some(error) = error.downcast_ref::<std::io::Error>() {
        return Some(io_word(error));
    }
    // A resolver hands its error on in a box, and the box is what stands in the chain.
    let own = error.downcast_ref::<Error>().or_else(|| error.downcast_ref::<Box<Error>>().map(AsRef::as_ref));
    own.map(|error| format!("looking the name up ({})", error.kind()))
}

fn stage_of(error: &reqwest::Error) -> &'static str {
    match error {
        _ if error.is_timeout() && error.is_connect() => "timed out connecting",
        _ if error.is_timeout() => "timed out waiting",
        _ if error.is_connect() => "connecting",
        _ if error.is_body() || error.is_decode() => "reading the answer",
        _ if error.is_redirect() => "a redirect",
        _ => "sending",
    }
}

/// The kind, and the system's own number for it, which tells apart what the kinds lump together.
#[must_use]
pub fn io_word(error: &std::io::Error) -> String {
    error.raw_os_error().map_or_else(
        || format!("I/O {:?}", error.kind()),
        |code| format!("I/O {:?} (system code {code})", error.kind()),
    )
}

/// What each suggests is in docs/DEVELOPMENT.md: a message that is not TLS is a block page, for one.
#[must_use]
pub fn tls_word(error: &rustls::Error) -> String {
    match error {
        rustls::Error::InvalidCertificate(why) => format!("TLS: the certificate is refused, {}", certificate_word(why)),
        rustls::Error::AlertReceived(alert) => format!("TLS: the other side sent the alert {alert:?}"),
        rustls::Error::PeerIncompatible(_) => "TLS: no version or cipher in common".to_string(),
        rustls::Error::InvalidMessage(_) => "TLS: what came is not TLS".to_string(),
        rustls::Error::PeerMisbehaved(_) => "TLS: the other side broke the protocol".to_string(),
        rustls::Error::InappropriateMessage { .. } | rustls::Error::InappropriateHandshakeMessage { .. } => {
            "TLS: a message out of place".to_string()
        }
        rustls::Error::DecryptError => "TLS: what came does not decrypt".to_string(),
        rustls::Error::NoApplicationProtocol => "TLS: no HTTP version in common".to_string(),
        error if tls::is_wrong_key(error) => "TLS: the key is not one of Proton's".to_string(),
        _ => "TLS: another failure".to_string(),
    }
}

const fn certificate_word(why: &CertificateError) -> &'static str {
    match why {
        CertificateError::UnknownIssuer => "its issuer is not trusted",
        CertificateError::Expired | CertificateError::ExpiredContext { .. } => "expired, or this clock is ahead",
        CertificateError::NotValidYet | CertificateError::NotValidYetContext { .. } => {
            "not valid yet, or this clock is behind"
        }
        CertificateError::NotValidForName | CertificateError::NotValidForNameContext { .. } => "made for another name",
        CertificateError::BadSignature => "its signature is wrong",
        CertificateError::Revoked => "revoked",
        CertificateError::BadEncoding => "it does not read",
        _ => "for another reason",
    }
}

#[cfg(test)]
mod tests;
