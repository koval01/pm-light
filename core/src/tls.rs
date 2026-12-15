//! Only Proton's own keys are accepted.
//!
//! A certificate authority that issues a certificate for proton.me, by mistake or under pressure, still does not
//! get to read the session. The pins are the ones Proton's Bridge trusts (`TrustedAPIPins`): when Proton retires
//! all three keys, this needs a release, and until then the client reports that it cannot reach Proton.

use base64::{Engine, engine::general_purpose::STANDARD};
use rustls::{
    ClientConfig, DigitallySignedStruct, Error, RootCertStore, SignatureScheme,
    client::{
        WebPkiServerVerifier,
        danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
    },
    crypto::{CryptoProvider, aws_lc_rs},
    pki_types::{CertificateDer, ServerName, UnixTime},
};
use sha2::{Digest, Sha256};
use std::sync::Arc;

/// proton.me: current, hot backup, cold backup.
pub const PROTON_PINS: &[&str] = &[
    "CT56BhOTmj5ZIPgb/xD5mH8rY3BLo/MlhP7oPyJUEDo=",
    "35Dx28/uzN3LeltkCBQ8RHK0tlNSa2kCpCRGNp34Gxc=",
    "qYIukVc63DEITct8sFT7ebIq5qsWmuscaIKeJx+5J5A=",
];

/// Proton's onion site: its own key, and the key of the authority that issued it.
///
/// A renewed certificate from the same authority still passes. The onion address itself already proves whose server
/// it is.
pub const ONION_PINS: &[&str] =
    &["fRKWzOayDIxBK43Cha3aUjFC/q0J7A2y6WUrycM/hpY=", "w9I8WrpHr1YAS0DugvLGsrI9Vm1yEkZAyllKxemXXf4="];

/// Both servers speak it, and leaving nothing older out there leaves nothing to be downgraded to.
const ONLY_TLS13: &[&rustls::SupportedProtocolVersion] = &[&rustls::version::TLS13];

const UNTRUSTED_KEY: &str = "the server's key is not one of Proton's";

/// Whether a key was refused for not being Proton's.
#[must_use]
pub fn is_wrong_key(error: &Error) -> bool {
    matches!(error, Error::General(text) if text == UNTRUSTED_KEY)
}

/// Whether a failed connection was refused by these checks, and not merely lost. A wrong key means
/// someone may be in the way, and calling that "no connection" would hide it.
pub fn is_refused_certificate(error: &(dyn std::error::Error + 'static)) -> bool {
    let mut current = Some(error);
    while let Some(error) = current {
        if let Some(refused) = error.downcast_ref::<Error>() {
            return matches!(refused, Error::InvalidCertificate(_)) || is_wrong_key(refused);
        }
        let inner = error.downcast_ref::<std::io::Error>().and_then(std::io::Error::get_ref);
        current = inner.map_or_else(|| error.source(), |inner| Some(inner as &(dyn std::error::Error + 'static)));
    }
    false
}

fn pin_of(certificate: &CertificateDer<'_>) -> Option<String> {
    let parsed = webpki::EndEntityCert::try_from(certificate).ok()?;
    Some(STANDARD.encode(Sha256::digest(parsed.subject_public_key_info().as_ref())))
}

/// The usual checks of the chain and the name, and then the key.
#[derive(Debug)]
struct Pinned {
    usual: Arc<WebPkiServerVerifier>,
    pins: Vec<String>,
    /// Whether an issuer's key may match too, and not only the server's own.
    issuers_too: bool,
}

impl ServerCertVerifier for Pinned {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        server_name: &ServerName<'_>,
        ocsp_response: &[u8],
        now: UnixTime,
    ) -> Result<ServerCertVerified, Error> {
        let verified = self.usual.verify_server_cert(end_entity, intermediates, server_name, ocsp_response, now)?;
        let known = |certificate: &CertificateDer<'_>| pin_of(certificate).is_some_and(|pin| self.pins.contains(&pin));
        // A server may send any certificate along, so an issuer counts only when it did sign the server's own.
        let by_issuer = || {
            intermediates.iter().filter(|issuer| known(issuer)).any(|issuer| {
                issued_by(issuer)
                    .is_ok_and(|one| one.verify_server_cert(end_entity, &[], server_name, &[], now).is_ok())
            })
        };
        if known(end_entity) || (self.issuers_too && by_issuer()) {
            Ok(verified)
        } else {
            Err(Error::General(UNTRUSTED_KEY.to_string()))
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        certificate: &CertificateDer<'_>,
        signature: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        self.usual.verify_tls12_signature(message, certificate, signature)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        certificate: &CertificateDer<'_>,
        signature: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        self.usual.verify_tls13_signature(message, certificate, signature)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.usual.supported_verify_schemes()
    }
}

/// What Quad9's certificate may chain to.
///
/// Quad9 publishes no pins and its certificates are renewed
/// yearly, so the trust is narrowed to one company's roots, the current one and its successors,
/// instead of every authority there is. The chain itself is checked as usual. A root is named by the SHA-256 of its
/// public key, as Proton's keys above: a name is only what a certificate says of itself.
pub const QUAD9_ROOTS: &[&str] = &[
    // DigiCert Global Root G2
    "i7WTqTvh0OioIruIfFR4kMPnBqrS2rdiVPl/s2uC/CY=",
    // DigiCert Global Root G3
    "uUwZgwDOxcBXrQcntwu+kYFpkiVkOaezL0WYEZ3anJc=",
    // DigiCert TLS ECC P384 Root G5
    "oC+voZLIy4HLE0FVT5wFtxzKKokLDRKY1oNkfJYe+98=",
    // DigiCert TLS RSA4096 Root G5
    "ape1HIIZ6T5d7GS61YBs3rD4NVvkfnVwELcCRW4Bqv0=",
];

/// The same for the other services a person may choose: the authority each uses now, and those it has used.
pub const CLOUDFLARE_ROOTS: &[&str] = &[
    // SSL.com Root Certification Authority ECC
    "oyD01TTXvpfBro3QSZc1vIlcMjrdLTiL/M9mLCPX+Zo=",
    // SSL.com Root Certification Authority RSA
    "0cRTd+vc1hjNFlHcLgLCHXUeWqn80bNDH/bs9qMTSPo=",
    // SSL.com TLS ECC Root CA 2022
    "G/ANXI8TwJTdF+AFBM8IiIUPEv0Gf6H5LA/b9guG4yE=",
    // SSL.com TLS RSA Root CA 2022
    "K89VOmb1cJAN3TK6bf4ezAbJGC1mLcG2Dh97dnwr3VQ=",
    // DigiCert Global Root G2
    "i7WTqTvh0OioIruIfFR4kMPnBqrS2rdiVPl/s2uC/CY=",
    // DigiCert Global Root G3
    "uUwZgwDOxcBXrQcntwu+kYFpkiVkOaezL0WYEZ3anJc=",
];

pub const GOOGLE_ROOTS: &[&str] = &[
    // GTS Root R1
    "hxqRlPTu1bMS/0DITB1SSu0vd4u/8l8TjPgfaAp63Gc=",
    // GTS Root R3
    "QXnt2YHvdHR3tJYmQIr0Paosp6t/nggsEGD4QJZ3Q0g=",
    // GTS Root R4
    "mEflZT5enoR1FuXLgYYGqnVEoZvmf9c2bVBpiOjYQ0c=",
];

pub const OPENDNS_ROOTS: &[&str] = &[
    // IdenTrust Commercial Root CA 1
    "B+hU8mp8vTiZJ6oEG/7xts0h3RQ4GK2UfcZVqeWH/og=",
    // DigiCert Global Root G2
    "i7WTqTvh0OioIruIfFR4kMPnBqrS2rdiVPl/s2uC/CY=",
    // DigiCert Global Root G3
    "uUwZgwDOxcBXrQcntwu+kYFpkiVkOaezL0WYEZ3anJc=",
];

/// The cryptography of every connection.
///
/// It offers X25519 together with ML-KEM first: what is recorded today cannot be opened by a quantum computer later. A
/// server that does not know it gets the usual exchange.
#[must_use]
pub fn provider() -> Arc<CryptoProvider> {
    Arc::new(aws_lc_rs::default_provider())
}

/// The same hash as `pin_of`, for a root of the built-in list, which keeps the key's description without the DER header
/// around it.
fn pin_of_root(key: &[u8]) -> Option<String> {
    const SEQUENCE: u8 = 0x30;
    let [.., high, low] = key.len().to_be_bytes();
    let mut hash = Sha256::new();
    match key.len() {
        0..0x80 => hash.update([SEQUENCE, low]),
        0x80..0x100 => hash.update([SEQUENCE, 0x81, low]),
        0x100..0x1_0000 => hash.update([SEQUENCE, 0x82, high, low]),
        _ => return None,
    }
    hash.update(key);
    Some(STANDARD.encode(hash.finalize()))
}

/// The roots of the built-in list whose keys are among `pins`.
fn pinned_roots(pins: &[&str]) -> RootCertStore {
    let wanted = |key: &[u8]| pin_of_root(key).is_some_and(|pin| pins.contains(&pin.as_str()));
    let mut roots = RootCertStore::empty();
    let all = webpki_roots::TLS_SERVER_ROOTS.iter();
    roots.extend(all.filter(|root| wanted(root.subject_public_key_info.as_ref())).cloned());
    roots
}

/// For a public DNS service: the named roots alone, and HTTP/2 only, which is all Quad9 speaks.
pub fn dns_config(roots: &[&str]) -> Result<ClientConfig, Error> {
    let mut config = ClientConfig::builder_with_provider(provider())
        .with_protocol_versions(ONLY_TLS13)?
        .with_root_certificates(pinned_roots(roots))
        .with_no_client_auth();
    config.alpn_protocols = vec![b"h2".to_vec()];
    Ok(config)
}

/// For a DNS server the person named, under whatever authority its owner chose and in an older TLS too. Only names
/// are asked over it: Proton's own connection never uses this.
pub fn own_dns_config() -> Result<ClientConfig, Error> {
    let mut roots = RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let mut config = ClientConfig::builder_with_provider(provider())
        .with_safe_default_protocol_versions()?
        .with_root_certificates(roots)
        .with_no_client_auth();
    config.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];
    Ok(config)
}

/// The usual checks, with `issuer` as the only one to be believed.
fn issued_by(issuer: &CertificateDer<'_>) -> Result<Arc<WebPkiServerVerifier>, Error> {
    let mut roots = RootCertStore::empty();
    roots.add(issuer.clone().into_owned())?;
    WebPkiServerVerifier::builder_with_provider(Arc::new(roots), provider())
        .build()
        .map_err(|e| Error::General(e.to_string()))
}

fn pinned_verifier(pins: &[&str], issuers_too: bool, roots: RootCertStore) -> Result<Pinned, Error> {
    let usual = WebPkiServerVerifier::builder_with_provider(Arc::new(roots), provider())
        .build()
        .map_err(|e| Error::General(e.to_string()))?;
    Ok(Pinned { usual, pins: pins.iter().map(ToString::to_string).collect(), issuers_too })
}

pub fn pinned_config(pins: &'static [&'static str]) -> Result<ClientConfig, Error> {
    pinned_config_with(pins, false)
}

/// For Proton's onion site, where the issuer's key counts as well.
pub fn onion_config() -> Result<ClientConfig, Error> {
    pinned_config_with(ONION_PINS, true)
}

fn pinned_config_with(pins: &'static [&'static str], issuers_too: bool) -> Result<ClientConfig, Error> {
    let mut roots = RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let verifier = pinned_verifier(pins, issuers_too, roots)?;
    let mut config = ClientConfig::builder_with_provider(provider())
        .with_protocol_versions(ONLY_TLS13)?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(verifier))
        .with_no_client_auth();
    // One connection for everything: a handshake for each parallel request costs more than its answer.
    config.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];
    Ok(config)
}

#[cfg(test)]
mod tests;
