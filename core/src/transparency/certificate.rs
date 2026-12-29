//! The certificate that makes the root of the tree public: from an authority Proton uses, for this root, and logged.

use super::{Fault, logs::Logs, timestamps};
use rustls::pki_types::{CertificateDer, TrustAnchor, UnixTime, pem::PemObject};
use std::time::Duration;
use webpki::{ALL_VERIFICATION_ALGS, EndEntityCert, KeyUsage};
use x509_parser::{certificate::X509Certificate, prelude::FromDer};

/// A chain of three is about 7 KB.
const MOST_TEXT: usize = 64 * 1024;
const MOST_CERTIFICATES: usize = 8;
/// The longest that Proton lets pass between two roots, in seconds.
const OLDEST: u64 = 72 * 60 * 60;

/// The owners of the roots in Mozilla's list, by the number Proton gives each authority: Let's Encrypt and `ZeroSSL`.
const fn owners(issuer: u8) -> &'static [&'static str] {
    match issuer {
        0 => &["ISRG"],
        1 => &["Sectigo Limited", "The USERTRUST Network"],
        _ => &[],
    }
}

fn is_owned(anchor: &TrustAnchor<'_>, owners: &[&str]) -> bool {
    owners.iter().any(|owner| anchor.subject.windows(owner.len()).any(|part| part == owner.as_bytes()))
}

/// Beside the name with the root in it a certificate has only a short one. Were there a second as long, one certificate
/// could stand for two trees.
fn stands_for<'a>(names: impl Iterator<Item = &'a str>, name: &str) -> bool {
    names.filter(|other| other.len() >= name.len()).eq([name])
}

/// When the certificate was issued, in seconds since 1970, if the chain in `text` holds at `now` for exactly `name`.
pub fn check(text: &str, issuer: u8, name: &str, now: u64, logs: &Logs) -> Result<u64, Fault> {
    if text.len() > MOST_TEXT {
        return Err(Fault::Unreadable);
    }
    let chain: Vec<_> = CertificateDer::pem_slice_iter(text.as_bytes())
        .take(MOST_CERTIFICATES)
        .collect::<Result<_, _>>()
        .map_err(|_| Fault::Unreadable)?;
    let (own, others) = chain.split_first().ok_or(Fault::Unreadable)?;
    let certificate = EndEntityCert::try_from(own).map_err(|_| Fault::Unreadable)?;

    let owners = owners(issuer);
    let anchors: Vec<_> =
        webpki_roots::TLS_SERVER_ROOTS.iter().filter(|anchor| is_owned(anchor, owners)).cloned().collect();
    let time = UnixTime::since_unix_epoch(Duration::from_secs(now));
    let path = certificate
        .verify_for_usage(ALL_VERIFICATION_ALGS, &anchors, others, time, KeyUsage::server_auth(), None, None)
        .map_err(|_| Fault::Certificate)?;

    if !stands_for(certificate.valid_dns_names(), name) {
        return Err(Fault::Name);
    }

    // Read a second time, by a parser that knows the logs' extension, once it is known to be an authority's.
    let (_, read) = X509Certificate::from_der(own).map_err(|_| Fault::Unreadable)?;
    timestamps::check(&read, path.issuer_spki().as_ref(), now, logs)?;
    let issued = u64::try_from(read.validity().not_before.timestamp()).map_err(|_| Fault::Unreadable)?;
    if now.saturating_sub(issued) > OLDEST { Err(Fault::Old) } else { Ok(issued) }
}

#[cfg(test)]
mod tests;
