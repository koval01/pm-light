//! What a certificate says of the one who holds it, for the page.
//!
//! Names, dates, the key, and whether the issuer that the file carries along vouches for it. Every string in a certificate was written by whoever made it, so each
//! goes through `safety::shown_line` before it is kept.

use crate::crypto::certified::{self, Refused};
use crate::safety::shown_line;
use der::{Encode as _, asn1::ObjectIdentifier as Oid};
use sha2_for_signatures::{Digest as _, Sha256};
use x509_cert::{Certificate, ext::pkix::SubjectAltName, ext::pkix::name::GeneralName, name::Name, time::Time};

/// Longer names are cut: a certificate may hold kilobytes in one.
const LONGEST_NAME: usize = 120;

const COMMON_NAME: Oid = Oid::new_unwrap("2.5.4.3");
const ORGANIZATION: Oid = Oid::new_unwrap("2.5.4.10");
const EMAIL_ADDRESS: Oid = Oid::new_unwrap("1.2.840.113549.1.9.1");
const SUBJECT_ALT_NAME: Oid = Oid::new_unwrap("2.5.29.17");

/// Who signed, as their certificate has it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Holder {
    pub name: Option<String>,
    pub email: Option<String>,
    pub organization: Option<String>,
    /// The issuer's common name, or its organisation when it has none.
    pub issuer: Option<String>,
    /// Seconds since 1970.
    pub valid_from: Option<i64>,
    pub valid_until: Option<i64>,
    /// "RSA 3072", "ECDSA P-256".
    pub key: Option<String>,
    /// SHA-256 of the certificate, as hexadecimal pairs.
    pub fingerprint: String,
    pub vouched: Vouched,
}

/// What the certificates in the file say of this one. None of it says who the holder is: that takes an issuer the
/// person trusts, which the app does not yet have.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Vouched {
    /// It names itself as its issuer, and its own key signed it.
    ByItself,
    /// Its issuer is in the file, and the issuer's key signed it.
    ByIncludedIssuer,
    /// A certificate in the file is named as its issuer, but the issuer's signature does not hold.
    Falsely,
    /// The issuer is not in the file, or its signature could not be checked.
    Unknown,
}

impl Holder {
    #[must_use]
    pub fn read(certificate: &Certificate, others: &[Certificate]) -> Self {
        let tbs = &certificate.tbs_certificate;
        let subject = &tbs.subject;
        let key = tbs.subject_public_key_info.to_der().ok();
        Self {
            name: attribute(subject, COMMON_NAME),
            email: attribute(subject, EMAIL_ADDRESS).or_else(|| alternative_email(certificate)),
            organization: attribute(subject, ORGANIZATION),
            issuer: attribute(&tbs.issuer, COMMON_NAME).or_else(|| attribute(&tbs.issuer, ORGANIZATION)),
            valid_from: seconds(tbs.validity.not_before),
            valid_until: seconds(tbs.validity.not_after),
            key: key.as_deref().and_then(certified::key_kind),
            fingerprint: fingerprint(certificate),
            vouched: vouched(certificate, others),
        }
    }

    /// Whether `moment` falls inside the certificate's dates.
    #[must_use]
    pub fn valid_at(&self, moment: i64) -> bool {
        self.valid_from.is_some_and(|from| from <= moment) && self.valid_until.is_some_and(|until| moment <= until)
    }
}

pub(super) fn seconds(time: Time) -> Option<i64> {
    i64::try_from(time.to_unix_duration().as_secs()).ok()
}

fn fingerprint(certificate: &Certificate) -> String {
    let der = certificate.to_der().unwrap_or_default();
    Sha256::digest(der).iter().map(|byte| format!("{byte:02X}")).collect::<Vec<_>>().join(":")
}

/// The first value of an attribute in a name, as text.
fn attribute(name: &Name, wanted: Oid) -> Option<String> {
    name.0.iter().flat_map(|rdn| rdn.0.iter()).filter(|pair| pair.oid == wanted).find_map(|pair| {
        let value = &pair.value;
        let text = value
            .decode_as::<der::asn1::Utf8StringRef<'_>>()
            .map(|text| text.as_str().to_string())
            .or_else(|_| value.decode_as::<der::asn1::PrintableStringRef<'_>>().map(|text| text.as_str().to_string()))
            .or_else(|_| value.decode_as::<der::asn1::Ia5StringRef<'_>>().map(|text| text.as_str().to_string()))
            .or_else(|_| value.decode_as::<der::asn1::TeletexStringRef<'_>>().map(|text| text.as_str().to_string()))
            .or_else(|_| value.decode_as::<der::asn1::BmpString>().map(|text| text.to_string()))
            .ok()?;
        let shown = shown_line(&text, LONGEST_NAME);
        (!shown.is_empty()).then_some(shown)
    })
}

fn alternative_email(certificate: &Certificate) -> Option<String> {
    let extensions = certificate.tbs_certificate.extensions.as_ref()?;
    let names = extensions.iter().find(|extension| extension.extn_id == SUBJECT_ALT_NAME)?;
    let names = <SubjectAltName as der::Decode>::from_der(names.extn_value.as_bytes()).ok()?;
    names.0.iter().find_map(|name| match name {
        GeneralName::Rfc822Name(address) => {
            let shown = shown_line(address.as_str(), LONGEST_NAME);
            (!shown.is_empty()).then_some(shown)
        }
        _ => None,
    })
}

const fn issuer_key_kind(issuer: &Certificate) -> Oid {
    issuer.tbs_certificate.subject_public_key_info.algorithm.oid
}

fn vouched(certificate: &Certificate, others: &[Certificate]) -> Vouched {
    let tbs = &certificate.tbs_certificate;
    let Ok(signed) = tbs.to_der() else { return Vouched::Unknown };
    let check = |issuer: &Certificate| -> Option<bool> {
        let key = issuer.tbs_certificate.subject_public_key_info.to_der().ok()?;
        let scheme = super::algorithm::certificate_scheme(&certificate.signature_algorithm)?;
        let signature = certificate.signature.as_bytes()?;
        match certified::verify(&key, scheme, &signed, signature) {
            Ok(good) => Some(good),
            // A key of another family cannot have made the signature; one of the same that is not read might have.
            Err(Refused::UnknownKey) if !super::algorithm::same_family(scheme, issuer_key_kind(issuer)) => Some(false),
            Err(Refused::UnknownKey | Refused::WeakKey) => None,
        }
    };
    if tbs.issuer == tbs.subject {
        return match check(certificate) {
            Some(true) => Vouched::ByItself,
            Some(false) => Vouched::Falsely,
            None => Vouched::Unknown,
        };
    }
    let answers: Vec<Option<bool>> =
        others.iter().filter(|other| other.tbs_certificate.subject == tbs.issuer).map(check).collect();
    if answers.contains(&Some(true)) {
        Vouched::ByIncludedIssuer
    } else if answers.contains(&Some(false)) {
        Vouched::Falsely
    } else {
        Vouched::Unknown
    }
}

#[cfg(test)]
mod tests;
