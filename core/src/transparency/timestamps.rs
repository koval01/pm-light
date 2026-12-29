//! What the public logs signed when the certificate was shown to them (RFC 6962).
//!
//! A log signs the certificate as it was before the logs' own signatures were put into it, so that form is built again
//! here. The crates for these signatures check them only when they come beside a certificate, not in it. The signature
//! is checked by `rustls-webpki`, and both certificate and extension are read by `x509-parser`.

use super::{Fault, logs::Logs, sha256};
use webpki::{aws_lc_rs::ECDSA_P256_SHA256, types::SignatureVerificationAlgorithm};
use x509_parser::{
    asn1_rs::{Any, Class, FromDer},
    certificate::X509Certificate,
    extensions::{ParsedExtension, SignedCertificateTimestamp},
    oid_registry::OID_CT_LIST_SCT,
};

/// `OID_CT_LIST_SCT` as it stands at the start of the extension.
const LOGS_EXTENSION: &[u8] = &[0x06, 0x0a, 0x2b, 0x06, 0x01, 0x04, 0x01, 0xd6, 0x79, 0x02, 0x04, 0x02];
const SEQUENCE: u8 = 0x30;
/// Where a certificate keeps its extensions.
const EXTENSIONS: u8 = 0xa3;

/// One log's word is enough, as for Proton's web client.
pub fn check(certificate: &X509Certificate<'_>, issuer_key: &[u8], now: u64, logs: &Logs) -> Result<(), Fault> {
    let extension = certificate.get_extension_unique(&OID_CT_LIST_SCT).map_err(|_| Fault::Unreadable)?;
    let Some(ParsedExtension::SCT(signed)) = extension.map(|found| found.parsed_extension()) else {
        return Err(Fault::Logs);
    };
    let logged = without_logs(certificate.tbs_certificate.as_ref()).ok_or(Fault::Unreadable)?;
    let issuer = sha256(&[issuer_key]);
    let vouches = |one: &SignedCertificateTimestamp<'_>| {
        one.timestamp / 1000 <= now
            && logs.key(one.id.key_id).is_some_and(|key| {
                entry(one, &issuer, &logged)
                    .is_some_and(|entry| ECDSA_P256_SHA256.verify_signature(key, &entry, one.signature.data).is_ok())
            })
    };
    if signed.iter().any(vouches) { Ok(()) } else { Err(Fault::Logs) }
}

/// The bytes a log signs, section 3.2: version 1, a certificate's timestamp, and an entry of the second kind, a
/// certificate not yet finished.
fn entry(one: &SignedCertificateTimestamp<'_>, issuer: &[u8; 32], logged: &[u8]) -> Option<Vec<u8>> {
    let [0, length @ ..] = u32::try_from(logged.len()).ok()?.to_be_bytes() else { return None };
    let more = one.extensions.0;
    let more_length = u16::try_from(more.len()).ok()?.to_be_bytes();
    let time = one.timestamp.to_be_bytes();
    Some([[0, 0].as_slice(), &time, &[0, 1], issuer, &length, logged, &more_length, more].concat())
}

/// The certificate's body without the logs' extension, everything else byte for byte as it was.
fn without_logs(body: &[u8]) -> Option<Vec<u8>> {
    let (_, whole) = Any::from_der(body).ok()?;
    let mut fields = Vec::new();
    for (field, raw) in pieces(whole.data)? {
        if field.class() == Class::ContextSpecific && field.tag().0 == 3 {
            let (_, list) = Any::from_der(field.data).ok()?;
            let kept: Vec<&[u8]> = pieces(list.data)?
                .into_iter()
                .filter(|(extension, _)| !extension.data.starts_with(LOGS_EXTENSION))
                .map(|(_, raw)| raw)
                .collect();
            fields.extend(wrapped(EXTENSIONS, &wrapped(SEQUENCE, &kept.concat())?)?);
        } else {
            fields.extend_from_slice(raw);
        }
    }
    wrapped(SEQUENCE, &fields)
}

/// The elements that stand one after another in `rest`, each with its bytes.
fn pieces(mut rest: &[u8]) -> Option<Vec<(Any<'_>, &[u8])>> {
    let mut found = Vec::new();
    while !rest.is_empty() {
        let (after, element) = Any::from_der(rest).ok()?;
        let (raw, _) = rest.split_at_checked(rest.len().checked_sub(after.len())?)?;
        found.push((element, raw));
        rest = after;
    }
    Some(found)
}

/// `inner` as one DER element: its tag, its length in the shortest form, itself.
fn wrapped(tag: u8, inner: &[u8]) -> Option<Vec<u8>> {
    let length: Vec<u8> = inner.len().to_be_bytes().into_iter().skip_while(|byte| *byte == 0).collect();
    let mut out = vec![tag];
    if inner.len() >= 0x80 {
        out.push(0x80 + u8::try_from(length.len()).ok()?);
        out.extend(length);
    } else {
        out.push(u8::try_from(inner.len()).ok()?);
    }
    out.extend_from_slice(inner);
    Some(out)
}

/// The body alone: what is made up never gets past the authority's signature.
#[cfg(feature = "fuzzing")]
pub fn read_for_fuzzing(bytes: &[u8]) {
    let _ = without_logs(bytes);
}

#[cfg(test)]
mod tests;
