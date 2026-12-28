//! Files signed with X.509 certificates, as CMS (RFC 5652).
//!
//! A `.p7s` beside the file it signs, a `.p7m` that holds its file, S/MIME mail (RFC 8551) of either shape, and the
//! signatures inside a PDF (`pdf.rs`). Each signer gets a verdict of its own, and the certificate it came with is read
//! for the page.
//!
//! A file says nothing of who stands behind a certificate: that needs an issuer the person trusts, which this
//! module does not have. So "intact" means only that the file is what this certificate's key signed.
//!
//! Everything here is hostile input. Sizes and counts are bounded before anything is decoded, BER goes through a
//! bounded rewrite (`ber.rs`), and what is weak or unknown is refused rather than called good.

mod algorithm;
mod ber;
pub mod holder;
mod pdf;
mod smime;

use crate::crypto::certified::{self, Hash, Refused};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use cms::{
    cert::CertificateChoices,
    content_info::ContentInfo,
    signed_data::{SignedData, SignerIdentifier, SignerInfo},
};
use der::{
    Decode as _, Encode as _,
    asn1::{ObjectIdentifier as Oid, OctetString},
};
pub use holder::{Holder, Vouched};
use x509_cert::{Certificate, attr::Attribute, time::Time};

/// The largest signature, signed file or mail taken in. A `.p7m` holds its file, so this is a file's size too.
pub const LARGEST: usize = 64 * 1024 * 1024;
/// More signers than this is not a document someone signed.
const MOST_SIGNERS: usize = 8;
const MOST_CERTIFICATES: usize = 16;

const SIGNED_DATA: Oid = Oid::new_unwrap("1.2.840.113549.1.7.2");
const ENVELOPED_DATA: Oid = Oid::new_unwrap("1.2.840.113549.1.7.3");
const CONTENT_TYPE: Oid = Oid::new_unwrap("1.2.840.113549.1.9.3");
const MESSAGE_DIGEST: Oid = Oid::new_unwrap("1.2.840.113549.1.9.4");
const SIGNING_TIME: Oid = Oid::new_unwrap("1.2.840.113549.1.9.5");
const SUBJECT_KEY_IDENTIFIER: Oid = Oid::new_unwrap("2.5.29.14");

/// Why a signature was not checked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unsupported {
    /// SHA-1 or MD5, which can be forged.
    WeakHash,
    /// RSA under 2048 bits.
    WeakKey,
    /// An algorithm not checked here.
    Algorithm,
    /// A key of a kind not checked here.
    Key,
    /// The certificate of the signer is not in the file.
    NoCertificate,
    /// A signature in a PDF whose place or contents cannot be read.
    Unreadable,
    /// A signature in a PDF that signs something of its own rather than the file: a time stamp, or the old form that
    /// signs a SHA-1 digest of it.
    NotOfFile,
}

/// Where a signer stands in a PDF.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InPdf {
    /// Which of the file's signatures this is, from 1, in the order they stand in the file.
    pub number: usize,
    pub of: usize,
    /// The file goes on past what this signature covers: something was added after it, which it says nothing of.
    pub added_after: bool,
}

/// What one signature says of the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// The file is what the certificate's key signed.
    Intact,
    /// The signature holds, but over other content: the file was changed after it was signed.
    Changed,
    /// The signature does not hold.
    Forged,
    Unsupported(Unsupported),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Signer {
    pub verdict: Verdict,
    pub holder: Option<Holder>,
    /// When the signer says they signed, in seconds since 1970. Their own clock: not proof.
    pub signed_at: Option<i64>,
    pub hash: Option<Hash>,
    pub in_pdf: Option<InPdf>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub signers: Vec<Signer>,
    /// The content the signature holds (`.p7m`, S/MIME of one part). What stood beside it was checked instead, if any.
    pub attached: Option<Vec<u8>>,
    pub content_length: usize,
    /// The `From` of a signed mail, to set beside the certificate's address.
    pub sender: Option<String>,
}

/// Why a file could not be read as a signature at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    TooLarge,
    /// Not DER, PEM or Base64 of a CMS structure.
    Unreadable,
    /// CMS, but not signed data.
    NotSigned,
    /// Encrypted rather than signed: it opens with a private key, not here.
    Encrypted,
    /// A detached signature, and no file given to check it against.
    NoContent,
    NoSigners,
    TooManySigners,
    TooManyCertificates,
    /// A mail, but not a signed one.
    NotSignedMail,
}

/// Checks a signature: CMS as DER, PEM or Base64, a whole S/MIME mail, or a PDF with the signatures it holds.
///
/// `content` is the file the signature signs; it is not needed when the signature holds its content, and a PDF is
/// its own.
///
/// # Errors
/// When the input is not a signature that can be read; a signature that is read always gives a report, whatever it
/// says.
pub fn check(signature: &[u8], content: Option<&[u8]>) -> Result<Report, Failure> {
    if signature.len() > LARGEST || content.is_some_and(|content| content.len() > LARGEST) {
        return Err(Failure::TooLarge);
    }
    if smime::is_mail(signature) {
        return smime::check(signature);
    }
    // A PDF holds its signatures and is its own content.
    if pdf::is_pdf(signature) {
        return pdf::check(signature);
    }
    read(&container(signature)?, content)
}

/// Whether `bytes` look like a mail rather than a bare signature: the app sorts the files chosen by this.
#[must_use]
pub fn is_mail(bytes: &[u8]) -> bool {
    smime::is_mail(bytes)
}

/// Whether `bytes` look like a signature of their own, in any form `check` reads.
#[must_use]
pub fn is_signature(bytes: &[u8]) -> bool {
    smime::is_mail(bytes) || pdf::is_signed(bytes) || container(bytes).is_ok_and(|der| der.first() == Some(&0x30))
}

/// The DER inside DER, PEM or bare Base64.
fn container(bytes: &[u8]) -> Result<Vec<u8>, Failure> {
    let start = bytes.iter().position(|byte| !byte.is_ascii_whitespace()).unwrap_or(bytes.len());
    let trimmed = bytes.get(start..).unwrap_or_default();
    if trimmed.first() == Some(&0x30) {
        return Ok(trimmed.to_vec());
    }
    let text = if trimmed.starts_with(b"-----BEGIN ") {
        let body = trimmed.splitn(2, |byte| *byte == b'\n').nth(1).ok_or(Failure::Unreadable)?;
        let end = body.windows(8).position(|window| window == b"-----END").ok_or(Failure::Unreadable)?;
        body.get(..end).ok_or(Failure::Unreadable)?
    } else {
        trimmed
    };
    let clean: Vec<u8> = text.iter().copied().filter(|byte| !byte.is_ascii_whitespace()).collect();
    let der = STANDARD.decode(clean).map_err(|_| Failure::Unreadable)?;
    if der.first() == Some(&0x30) { Ok(der) } else { Err(Failure::Unreadable) }
}

/// Reads CMS, in BER or DER, and checks every signer in it.
fn read(bytes: &[u8], external: Option<&[u8]>) -> Result<Report, Failure> {
    let der = ber::to_der(bytes).map_err(|_| Failure::Unreadable)?;
    let info = ContentInfo::from_der(&der).map_err(|_| Failure::Unreadable)?;
    if info.content_type == ENVELOPED_DATA {
        return Err(Failure::Encrypted);
    }
    if info.content_type != SIGNED_DATA {
        return Err(Failure::NotSigned);
    }
    let signed: SignedData = info.content.decode_as().map_err(|_| Failure::Unreadable)?;
    let signer_count = signed.signer_infos.0.len();
    if signer_count == 0 {
        return Err(Failure::NoSigners);
    }
    if signer_count > MOST_SIGNERS {
        return Err(Failure::TooManySigners);
    }
    let choices = signed.certificates.as_ref().map_or(&[][..], |set| set.0.as_slice());
    if choices.len() > MOST_CERTIFICATES {
        return Err(Failure::TooManyCertificates);
    }
    let certificates: Vec<Certificate> = choices
        .iter()
        .filter_map(|choice| match choice {
            CertificateChoices::Certificate(certificate) => Some(certificate.clone()),
            CertificateChoices::Other(_) => None,
        })
        .collect();

    let encapsulated = &signed.encap_content_info;
    let attached = encapsulated.econtent.as_ref().map(|content| content.value().to_vec());
    // What stands beside a signature is what the person sees, so it goes before a copy the signature holds: a copy that
    // differs would vouch for something else.
    let content = external.or(attached.as_deref()).ok_or(Failure::NoContent)?;
    let signers = signed
        .signer_infos
        .0
        .iter()
        .map(|info| check_signer(info, content, encapsulated.econtent_type, &certificates))
        .collect();
    Ok(Report { signers, content_length: content.len(), attached, sender: None })
}

fn check_signer(info: &SignerInfo, content: &[u8], content_type: Oid, certificates: &[Certificate]) -> Signer {
    let certificate = certificates.iter().find(|certificate| identifies(&info.sid, certificate));
    let holder = certificate.map(|certificate| Holder::read(certificate, certificates));
    let attributes = info.signed_attrs.as_ref().map_or(&[][..], der::asn1::SetOfVec::as_slice);
    let signed_at = attribute(attributes, SIGNING_TIME)
        .and_then(|value| value.to_der().ok())
        .and_then(|der| Time::from_der(&der).ok())
        .and_then(holder::seconds);
    let hash = algorithm::digest(&info.digest_alg).ok();
    let verdict = verdict(info, content, content_type, certificate);
    Signer { verdict, holder, signed_at, hash, in_pdf: None }
}

fn verdict(info: &SignerInfo, content: &[u8], content_type: Oid, certificate: Option<&Certificate>) -> Verdict {
    let hash = match algorithm::digest(&info.digest_alg) {
        Ok(hash) => hash,
        Err(why) => return Verdict::Unsupported(why),
    };
    let scheme = match algorithm::signer_scheme(&info.signature_algorithm, hash) {
        Ok(scheme) => scheme,
        Err(why) => return Verdict::Unsupported(why),
    };
    let Some(certificate) = certificate else { return Verdict::Unsupported(Unsupported::NoCertificate) };
    let Ok(key) = certificate.tbs_certificate.subject_public_key_info.to_der() else {
        return Verdict::Unsupported(Unsupported::Key);
    };

    // With signed attributes, the signature covers them, and they name the content by its digest (RFC 5652, 5.4).
    let (signed, digest_matches) = match &info.signed_attrs {
        Some(attributes) => {
            let Ok(signed) = attributes.to_der() else { return Verdict::Forged };
            let named_type =
                attribute(attributes.as_slice(), CONTENT_TYPE).and_then(|value| value.decode_as::<Oid>().ok());
            let digest = attribute(attributes.as_slice(), MESSAGE_DIGEST)
                .and_then(|value| value.decode_as::<OctetString>().ok());
            // Both are required: without them the signature says nothing of this content.
            let (Some(named_type), Some(digest)) = (named_type, digest) else { return Verdict::Forged };
            let matches = named_type == content_type && digest.as_bytes() == hash.digest(content).as_slice();
            (signed, matches)
        }
        None => (content.to_vec(), true),
    };
    match certified::verify(&key, scheme, &signed, info.signature.as_bytes()) {
        Ok(true) if digest_matches => Verdict::Intact,
        Ok(true) => Verdict::Changed,
        Ok(false) => Verdict::Forged,
        Err(Refused::WeakKey) => Verdict::Unsupported(Unsupported::WeakKey),
        Err(Refused::UnknownKey) => Verdict::Unsupported(Unsupported::Key),
    }
}

/// The single value of a signed attribute. One with several values, or named twice, is not trusted.
fn attribute(attributes: &[Attribute], wanted: Oid) -> Option<&der::Any> {
    let mut found = attributes.iter().filter(|attribute| attribute.oid == wanted);
    let only = found.next()?;
    if found.next().is_some() || only.values.len() != 1 {
        return None;
    }
    only.values.get(0)
}

fn identifies(sid: &SignerIdentifier, certificate: &Certificate) -> bool {
    let tbs = &certificate.tbs_certificate;
    match sid {
        SignerIdentifier::IssuerAndSerialNumber(id) => id.issuer == tbs.issuer && id.serial_number == tbs.serial_number,
        SignerIdentifier::SubjectKeyIdentifier(id) => tbs.extensions.as_ref().is_some_and(|extensions| {
            extensions.iter().any(|extension| {
                extension.extn_id == SUBJECT_KEY_IDENTIFIER
                    && OctetString::from_der(extension.extn_value.as_bytes())
                        .is_ok_and(|value| value.as_bytes() == id.0.as_bytes())
            })
        }),
    }
}

#[cfg(test)]
mod tests;
