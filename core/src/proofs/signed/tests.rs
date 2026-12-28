use super::{Failure, LARGEST, Report, Unsupported, Verdict, Vouched, check, is_mail, is_signature};
use crate::crypto::certified::Hash;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use cms::{
    cert::CertificateChoices,
    content_info::ContentInfo,
    signed_data::{CertificateSet, SignedData, SignerIdentifier, SignerInfos},
};
use der::{
    Any, Decode as _, Encode as _,
    asn1::{ObjectIdentifier as Oid, OctetString, SetOfVec},
};
use p256::ecdsa::{Signature, SigningKey, signature::hazmat::PrehashSigner as _};
use p256::pkcs8::EncodePublicKey as _;
use sha2_for_signatures::{Digest as _, Sha256};
use x509_cert::{
    attr::{Attribute, AttributeValue},
    spki::SubjectPublicKeyInfoOwned,
    time::Time,
};

const SIGNED_DATA: Oid = Oid::new_unwrap("1.2.840.113549.1.7.2");
const DATA: Oid = Oid::new_unwrap("1.2.840.113549.1.7.1");
const CONTENT_TYPE: Oid = Oid::new_unwrap("1.2.840.113549.1.9.3");
const MESSAGE_DIGEST: Oid = Oid::new_unwrap("1.2.840.113549.1.9.4");
const SIGNING_TIME: Oid = Oid::new_unwrap("1.2.840.113549.1.9.5");

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(format!("{}/src/proofs/signed/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

fn letter() -> Vec<u8> {
    fixture("letter.txt")
}

fn verdicts(report: &Report) -> Vec<Verdict> {
    report.signers.iter().map(|signer| signer.verdict).collect()
}

fn detached(name: &str) -> Report {
    check(&fixture(name), Some(&letter())).unwrap()
}

fn of_changed_letter(name: &str) -> Report {
    check(&fixture(name), Some(&fixture("letter-changed.txt"))).unwrap()
}

#[test]
fn signatures_made_by_openssl_are_intact() {
    let cases = [
        ("rsa-sha256.p7s", Hash::Sha256),
        ("rsa-sha512.p7s", Hash::Sha512),
        ("rsa-pss.p7s", Hash::Sha256),
        ("ec256-sha256.p7s", Hash::Sha256),
        ("ec384-sha384.p7s", Hash::Sha384),
        ("rsa-no-attributes.p7s", Hash::Sha256),
        ("rsa-key-id.p7s", Hash::Sha256),
        ("san-only.p7s", Hash::Sha256),
    ];
    for (name, hash) in cases {
        let report = detached(name);
        assert_eq!(verdicts(&report), [Verdict::Intact], "{name}");
        let signer = report.signers.first().unwrap();
        assert_eq!(signer.hash, Some(hash), "{name}");
        assert!(signer.holder.is_some(), "{name}");
        assert_eq!(report.attached, None, "{name}");
        assert_eq!(report.content_length, letter().len(), "{name}");
        assert_eq!(report.sender, None, "{name}");
    }
}

#[test]
fn a_letter_changed_after_signing_is_told_from_a_forgery() {
    for name in ["rsa-sha256.p7s", "rsa-pss.p7s", "ec256-sha256.p7s", "ec384-sha384.p7s", "rsa-key-id.p7s"] {
        assert_eq!(verdicts(&of_changed_letter(name)), [Verdict::Changed], "{name}");
    }
    // Without signed attributes the signature is over the letter itself, so a change breaks the signature.
    assert_eq!(verdicts(&of_changed_letter("rsa-no-attributes.p7s")), [Verdict::Forged]);
}

#[test]
fn every_signer_gets_a_verdict_of_their_own() {
    let report = detached("two-signers.p7s");
    assert_eq!(verdicts(&report), [Verdict::Intact, Verdict::Intact]);
    let keys: Vec<_> =
        report.signers.iter().map(|signer| signer.holder.as_ref().unwrap().key.clone().unwrap()).collect();
    assert!(keys.contains(&"RSA 2048".to_string()) && keys.contains(&"ECDSA P-256".to_string()), "{keys:?}");
    assert_eq!(verdicts(&of_changed_letter("two-signers.p7s")), [Verdict::Changed, Verdict::Changed]);
}

#[test]
fn what_is_weak_is_refused_rather_than_checked() {
    assert_eq!(verdicts(&detached("rsa-sha1.p7s")), [Verdict::Unsupported(Unsupported::WeakHash)]);
    assert_eq!(verdicts(&detached("weak-rsa.p7s")), [Verdict::Unsupported(Unsupported::WeakKey)]);
    // Refused even when the letter was changed: a weak signature is never called anything else.
    assert_eq!(verdicts(&of_changed_letter("rsa-sha1.p7s")), [Verdict::Unsupported(Unsupported::WeakHash)]);
    assert_eq!(detached("rsa-sha1.p7s").signers.first().unwrap().hash, None);
}

#[test]
fn a_signer_without_a_certificate_is_not_checked() {
    let report = detached("rsa-no-certificates.p7s");
    assert_eq!(verdicts(&report), [Verdict::Unsupported(Unsupported::NoCertificate)]);
    assert_eq!(report.signers.first().unwrap().holder, None);
}

#[test]
fn a_signature_that_holds_its_letter_needs_no_other() {
    for name in ["ec256-attached.p7m", "rsa-streamed.p7m"] {
        let report = check(&fixture(name), None).unwrap();
        assert_eq!(verdicts(&report), [Verdict::Intact], "{name}");
        assert_eq!(report.attached, Some(letter()), "{name}");
        // A file given beside it is what is asked about: the letter inside does not vouch for another.
        assert_eq!(verdicts(&detached(name)), [Verdict::Intact], "{name}");
        assert_eq!(verdicts(&of_changed_letter(name)), [Verdict::Changed], "{name}");
    }
}

#[test]
fn a_detached_signature_with_nothing_to_check_says_so() {
    assert_eq!(check(&fixture("rsa-sha256.p7s"), None), Err(Failure::NoContent));
}

#[test]
fn pem_and_bare_base64_are_read_as_der_is() {
    assert_eq!(verdicts(&detached("rsa-sha256.pem")), [Verdict::Intact]);
    let base64 = STANDARD.encode(fixture("rsa-sha256.p7s"));
    assert_eq!(verdicts(&check(base64.as_bytes(), Some(&letter())).unwrap()), [Verdict::Intact]);
    let wrapped: Vec<u8> = base64.as_bytes().chunks(64).flat_map(|line| [line, b"\r\n"].concat()).collect();
    assert_eq!(verdicts(&check(&wrapped, Some(&letter())).unwrap()), [Verdict::Intact]);
    let mut spaced = b"\n\n  ".to_vec();
    spaced.extend(fixture("rsa-sha256.p7s"));
    assert_eq!(verdicts(&check(&spaced, Some(&letter())).unwrap()), [Verdict::Intact]);
}

#[test]
fn broken_armour_is_unreadable() {
    for broken in [
        &b"-----BEGIN PKCS7-----"[..],
        b"-----BEGIN PKCS7-----\nMIIB\n",
        b"-----BEGIN PKCS7-----\n!!!!\n-----END PKCS7-----\n",
        b"-----BEGIN PKCS7-----\nAAAA\n-----END PKCS7-----\n",
    ] {
        assert_eq!(check(broken, Some(&letter())), Err(Failure::Unreadable), "{}", String::from_utf8_lossy(broken));
    }
}

#[test]
fn what_is_no_signature_is_unreadable() {
    for rubbish in [&b""[..], b"   ", b"hello", &[0x30], &[0x30, 0x00], &[0x30, 0x03, 0x02, 0x01, 0x05], &[0xff; 100]] {
        assert_eq!(check(rubbish, Some(&letter())), Err(Failure::Unreadable), "{rubbish:02x?}");
    }
    let mut cut = fixture("rsa-sha256.p7s");
    cut.truncate(cut.len() - 10);
    assert_eq!(check(&cut, Some(&letter())), Err(Failure::Unreadable));
}

#[test]
fn cms_that_is_not_signed_is_named_as_such() {
    let data = ContentInfo {
        content_type: DATA,
        content: Any::encode_from(&OctetString::new(b"x".to_vec()).unwrap()).unwrap(),
    };
    assert_eq!(check(&data.to_der().unwrap(), Some(&letter())), Err(Failure::NotSigned));
    assert_eq!(check(&fixture("encrypted.p7m"), None), Err(Failure::Encrypted));
}

#[test]
fn too_large_is_refused_before_anything_is_read() {
    let large = vec![0x30; LARGEST + 1];
    assert_eq!(check(&large, None), Err(Failure::TooLarge));
    assert_eq!(check(&fixture("rsa-sha256.p7s"), Some(&large)), Err(Failure::TooLarge));
    // The limit is the 64 MiB the page promises, and a signature or a file at the limit itself is read.
    assert_eq!(LARGEST, 64 << 20);
    assert_eq!(check(&vec![b' '; LARGEST], None), Err(Failure::Unreadable));
    let at_limit = vec![0; LARGEST];
    assert_eq!(
        check(&fixture("rsa-sha256.p7s"), Some(&at_limit)).map(|report| verdicts(&report)),
        Ok(vec![Verdict::Changed])
    );
}

#[test]
fn the_counts_of_signers_and_certificates_are_bounded() {
    assert_eq!(detached("signers-8.p7s").signers.len(), 8);
    assert!(verdicts(&detached("signers-8.p7s")).iter().all(|verdict| *verdict == Verdict::Intact));
    assert_eq!(check(&fixture("signers-9.p7s"), Some(&letter())), Err(Failure::TooManySigners));
    assert_eq!(verdicts(&detached("certificates-16.p7s")), [Verdict::Intact]);
    assert_eq!(check(&fixture("certificates-17.p7s"), Some(&letter())), Err(Failure::TooManyCertificates));
}

fn signed_data(name: &str) -> SignedData {
    ContentInfo::from_der(&fixture(name)).unwrap().content.decode_as().unwrap()
}

fn wrapped(signed: &SignedData) -> Vec<u8> {
    ContentInfo { content_type: SIGNED_DATA, content: Any::encode_from(signed).unwrap() }.to_der().unwrap()
}

#[test]
fn a_file_with_no_signer_is_refused() {
    let mut signed = signed_data("rsa-sha256.p7s");
    signed.signer_infos = SignerInfos(SetOfVec::new());
    assert_eq!(check(&wrapped(&signed), Some(&letter())), Err(Failure::NoSigners));
}

#[test]
fn a_flipped_bit_in_a_signature_is_a_forgery() {
    for name in ["rsa-sha256.p7s", "ec256-sha256.p7s", "rsa-no-attributes.p7s"] {
        let mut signed = signed_data(name);
        let mut infos = signed.signer_infos.0.into_vec();
        let info = infos.first_mut().unwrap();
        let mut bytes = info.signature.as_bytes().to_vec();
        let middle = bytes.len() / 2;
        bytes[middle] ^= 1;
        info.signature = OctetString::new(bytes).unwrap();
        signed.signer_infos = SignerInfos(SetOfVec::try_from(infos).unwrap());
        assert_eq!(verdicts(&check(&wrapped(&signed), Some(&letter())).unwrap()), [Verdict::Forged], "{name}");
    }
}

/// The EC fixture signed again by a key of the test's own, after `edit` changes its signed attributes: the only way
/// to make a signature that holds over attributes no honest signer would write.
fn resigned(edit: impl FnOnce(&mut Vec<Attribute>)) -> Vec<u8> {
    let mut signed = signed_data("ec256-sha256.p7s");
    let key = SigningKey::from_slice(&[7; 32]).unwrap();
    let public = key.verifying_key().to_public_key_der().unwrap();
    let spki = SubjectPublicKeyInfoOwned::from_der(public.as_bytes()).unwrap();
    let mut infos = signed.signer_infos.0.into_vec();
    let mut info = infos.remove(0);
    let SignerIdentifier::IssuerAndSerialNumber(id) = &info.sid else {
        panic!("the fixture names its signer by issuer")
    };
    let certificates = signed.certificates.take().unwrap().0.into_vec().into_iter().map(|choice| match choice {
        CertificateChoices::Certificate(mut certificate)
            if certificate.tbs_certificate.serial_number == id.serial_number =>
        {
            certificate.tbs_certificate.subject_public_key_info = spki.clone();
            CertificateChoices::Certificate(certificate)
        }
        other => other,
    });
    signed.certificates = Some(CertificateSet(SetOfVec::try_from(certificates.collect::<Vec<_>>()).unwrap()));
    let mut attributes = info.signed_attrs.take().unwrap().into_vec();
    edit(&mut attributes);
    let attributes = SetOfVec::try_from(attributes).unwrap();
    let digest = Sha256::digest(attributes.to_der().unwrap());
    let signature: Signature = key.sign_prehash(&digest).unwrap();
    info.signature = OctetString::new(signature.to_der().as_bytes()).unwrap();
    info.signed_attrs = Some(attributes);
    signed.signer_infos = SignerInfos(SetOfVec::try_from(vec![info]).unwrap());
    wrapped(&signed)
}

fn verdict_of(bytes: &[u8]) -> Verdict {
    *verdicts(&check(bytes, Some(&letter())).unwrap()).first().unwrap()
}

fn value(of: &impl der::Encode) -> AttributeValue {
    Any::from_der(&of.to_der().unwrap()).unwrap()
}

fn without(attributes: &mut Vec<Attribute>, oid: Oid) {
    attributes.retain(|attribute| attribute.oid != oid);
}

#[test]
fn the_test_key_makes_signatures_that_hold() {
    assert_eq!(verdict_of(&resigned(|_| {})), Verdict::Intact);
}

#[test]
fn signed_attributes_without_a_digest_or_a_type_say_nothing_of_the_letter() {
    assert_eq!(verdict_of(&resigned(|attributes| without(attributes, MESSAGE_DIGEST))), Verdict::Forged);
    assert_eq!(verdict_of(&resigned(|attributes| without(attributes, CONTENT_TYPE))), Verdict::Forged);
}

#[test]
fn a_digest_or_a_type_named_twice_is_not_trusted() {
    let twice = |oid: Oid, other: AttributeValue| {
        resigned(move |attributes| {
            let mut copy = attributes.iter().find(|attribute| attribute.oid == oid).unwrap().clone();
            copy.values.insert(other).unwrap();
            without(attributes, oid);
            attributes.push(copy);
        })
    };
    assert_eq!(verdict_of(&twice(MESSAGE_DIGEST, value(&OctetString::new(vec![0; 32]).unwrap()))), Verdict::Forged);
    assert_eq!(verdict_of(&twice(CONTENT_TYPE, value(&SIGNED_DATA))), Verdict::Forged);
    // The attribute named twice, once with the right value.
    let again = resigned(|attributes| {
        let wrong = OctetString::new(vec![0; 32]).unwrap();
        attributes.push(Attribute { oid: MESSAGE_DIGEST, values: SetOfVec::try_from(vec![value(&wrong)]).unwrap() });
    });
    assert_eq!(verdict_of(&again), Verdict::Forged);
}

#[test]
fn a_digest_of_something_else_is_a_change() {
    let other = resigned(|attributes| {
        without(attributes, MESSAGE_DIGEST);
        let digest = OctetString::new(Sha256::digest(b"another letter").to_vec()).unwrap();
        attributes.push(Attribute { oid: MESSAGE_DIGEST, values: SetOfVec::try_from(vec![value(&digest)]).unwrap() });
    });
    assert_eq!(verdict_of(&other), Verdict::Changed);
    let short = resigned(|attributes| {
        without(attributes, MESSAGE_DIGEST);
        let digest = OctetString::new(Sha256::digest(letter()).get(..16).unwrap().to_vec()).unwrap();
        attributes.push(Attribute { oid: MESSAGE_DIGEST, values: SetOfVec::try_from(vec![value(&digest)]).unwrap() });
    });
    assert_eq!(verdict_of(&short), Verdict::Changed);
}

#[test]
fn a_type_other_than_the_content_is_a_change() {
    let other = resigned(|attributes| {
        without(attributes, CONTENT_TYPE);
        attributes
            .push(Attribute { oid: CONTENT_TYPE, values: SetOfVec::try_from(vec![value(&SIGNED_DATA)]).unwrap() });
    });
    assert_eq!(verdict_of(&other), Verdict::Changed);
}

#[test]
fn the_signing_time_is_read_when_there_is_one() {
    let at =
        Time::UtcTime(der::asn1::UtcTime::from_unix_duration(std::time::Duration::from_secs(1_700_000_000)).unwrap());
    let report = check(
        &resigned(|attributes| {
            without(attributes, SIGNING_TIME);
            attributes.push(Attribute { oid: SIGNING_TIME, values: SetOfVec::try_from(vec![value(&at)]).unwrap() });
        }),
        Some(&letter()),
    )
    .unwrap();
    assert_eq!(report.signers.first().unwrap().signed_at, Some(1_700_000_000));
    let none = check(&resigned(|attributes| without(attributes, SIGNING_TIME)), Some(&letter())).unwrap();
    assert_eq!(none.signers.first().unwrap().signed_at, None);
    assert_eq!(verdicts(&none), [Verdict::Intact]);
    let rubbish = check(
        &resigned(|attributes| {
            without(attributes, SIGNING_TIME);
            attributes.push(Attribute { oid: SIGNING_TIME, values: SetOfVec::try_from(vec![value(&DATA)]).unwrap() });
        }),
        Some(&letter()),
    )
    .unwrap();
    assert_eq!(rubbish.signers.first().unwrap().signed_at, None);
}

#[test]
fn openssl_writes_the_signing_time_and_it_is_read() {
    let signer = detached("rsa-sha256.p7s").signers.into_iter().next().unwrap();
    let signed_at = signer.signed_at.unwrap();
    let holder = signer.holder.unwrap();
    assert!(holder.valid_at(signed_at));
    assert_eq!(detached("rsa-no-attributes.p7s").signers.first().unwrap().signed_at, None);
}

#[test]
fn a_certificate_that_had_expired_when_it_signed_is_seen_as_such() {
    let signer = detached("expired.p7s").signers.into_iter().next().unwrap();
    assert_eq!(signer.verdict, Verdict::Intact);
    let holder = signer.holder.unwrap();
    assert_eq!(holder.valid_until, Some(1_580_515_200));
    assert!(!holder.valid_at(signer.signed_at.unwrap()));
}

#[test]
fn the_issuer_in_the_file_is_checked_and_an_impostor_found_out() {
    let vouched = |name: &str| detached(name).signers.first().unwrap().holder.as_ref().unwrap().vouched;
    assert_eq!(vouched("rsa-sha256.p7s"), Vouched::ByIncludedIssuer);
    assert_eq!(vouched("rsa-without-issuer.p7s"), Vouched::Unknown);
    assert_eq!(vouched("rsa-impostor-issuer.p7s"), Vouched::Falsely);
    assert_eq!(vouched("rsa-impostor-ec-issuer.p7s"), Vouched::Falsely);
    assert_eq!(vouched("signers-8.p7s"), Vouched::ByItself);
    // The verdict on the letter does not depend on any of it.
    assert_eq!(verdicts(&detached("rsa-impostor-issuer.p7s")), [Verdict::Intact]);
}

/// The fixture with every certificate but the signer's changed by `edit`.
fn with_issuer(name: &str, edit: impl Fn(&mut x509_cert::Certificate)) -> Vec<u8> {
    let mut signed = signed_data(name);
    let infos = signed.signer_infos.0.as_slice();
    let SignerIdentifier::IssuerAndSerialNumber(id) = &infos.first().unwrap().sid else {
        panic!("the fixture names its signer by issuer")
    };
    let serial = id.serial_number.clone();
    let certificates = signed.certificates.take().unwrap().0.into_vec().into_iter().map(|choice| match choice {
        CertificateChoices::Certificate(mut certificate) if certificate.tbs_certificate.serial_number != serial => {
            edit(&mut certificate);
            CertificateChoices::Certificate(certificate)
        }
        other => other,
    });
    signed.certificates = Some(CertificateSet(SetOfVec::try_from(certificates.collect::<Vec<_>>()).unwrap()));
    wrapped(&signed)
}

#[test]
fn an_issuer_whose_key_cannot_be_read_neither_vouches_nor_is_an_impostor() {
    // A key of the right family that is not read might still have made the signature: nothing is said of it.
    let unreadable = with_issuer("rsa-sha256.p7s", |issuer| {
        issuer.tbs_certificate.subject_public_key_info.subject_public_key =
            der::asn1::BitString::from_bytes(&[0]).unwrap();
    });
    let report = check(&unreadable, Some(&letter())).unwrap();
    let signer = report.signers.first().unwrap();
    assert_eq!(signer.holder.as_ref().unwrap().vouched, Vouched::Unknown);
    assert_eq!(signer.verdict, Verdict::Intact);
}

#[test]
fn a_signer_is_found_only_by_both_its_issuer_and_its_serial() {
    for (issuer, serial) in [(false, true), (true, false)] {
        let mut signed = signed_data("rsa-sha256.p7s");
        let mut infos = signed.signer_infos.0.into_vec();
        let info = infos.first_mut().unwrap();
        let SignerIdentifier::IssuerAndSerialNumber(id) = &mut info.sid else {
            panic!("the fixture names its signer by issuer")
        };
        if serial {
            id.serial_number = x509_cert::serial_number::SerialNumber::new(&[0x7f, 0x01]).unwrap();
        }
        if issuer {
            id.issuer = x509_cert::name::Name::default();
        }
        signed.signer_infos = SignerInfos(SetOfVec::try_from(infos).unwrap());
        assert_eq!(
            verdicts(&check(&wrapped(&signed), Some(&letter())).unwrap()),
            [Verdict::Unsupported(Unsupported::NoCertificate)],
            "issuer changed: {issuer}, serial changed: {serial}"
        );
    }
}

#[test]
fn a_signer_named_by_a_key_id_is_found_only_by_that_id() {
    assert_eq!(verdicts(&detached("rsa-key-id.p7s")), [Verdict::Intact]);
    let mut signed = signed_data("rsa-key-id.p7s");
    let mut infos = signed.signer_infos.0.into_vec();
    let SignerIdentifier::SubjectKeyIdentifier(id) = &mut infos.first_mut().unwrap().sid else {
        panic!("the fixture names its signer by key id")
    };
    id.0 = OctetString::new(vec![0x5a; 20]).unwrap();
    signed.signer_infos = SignerInfos(SetOfVec::try_from(infos).unwrap());
    assert_eq!(
        verdicts(&check(&wrapped(&signed), Some(&letter())).unwrap()),
        [Verdict::Unsupported(Unsupported::NoCertificate)]
    );
}

#[test]
fn mail_and_signatures_are_told_apart() {
    assert!(is_mail(&fixture("smime-detached.eml")));
    assert!(is_mail(&fixture("smime-opaque.eml")));
    for name in ["rsa-sha256.p7s", "rsa-sha256.pem", "ec256-attached.p7m", "letter.txt"] {
        assert!(!is_mail(&fixture(name)), "{name}");
    }
    for name in ["rsa-sha256.p7s", "rsa-sha256.pem", "ec256-attached.p7m", "smime-opaque.eml", "encrypted.p7m"] {
        assert!(is_signature(&fixture(name)), "{name}");
    }
    assert!(is_signature(STANDARD.encode(fixture("rsa-sha256.p7s")).as_bytes()));
    for not in [fixture("letter.txt"), b"%PDF-1.7\n".to_vec(), vec![0x89, b'P', b'N', b'G'], vec![]] {
        assert!(!is_signature(&not), "{not:02x?}");
    }
}
