use super::{Card, Chosen, Job, Sorted, failure_key, sheet_cards, signed_cards, sort};
use pm_light_core::{
    proofs::{
        seal::SealedMail,
        signed::{self, Failure},
    },
    service::proofs::{PrintCheck, SealCheck, SheetReport},
};

fn fixture(name: &str) -> Vec<u8> {
    let core = concat!(env!("CARGO_MANIFEST_DIR"), "/../core/src/proofs/signed/fixtures/");
    std::fs::read(format!("{core}{name}")).unwrap()
}

/// Says each key back, with its placeholders, so a test reads which words were chosen.
fn say(key: &str) -> String {
    match key {
        "check.signedBy" => "signed by {signer}".into(),
        "check.changedAfter" => "changed after {signer}".into(),
        "check.signerClock" => "{moment} by their clock".into(),
        "check.validRange" => "{from}..{until}".into(),
        "check.signatureOf" => "{number}/{count}".into(),
        "printCheck.genuine" => "genuine by {signer}".into(),
        "printCheck.forged" => "forged by {signer}".into(),
        "printCheck.noKey" => "no key for {signer}".into(),
        "printCheck.incomplete" => "{have} of {need}".into(),
        _ => key.into(),
    }
}

fn moment(seconds: i64) -> String {
    format!("@{seconds}")
}

fn chosen(name: &str, bytes: Vec<u8>) -> Chosen {
    Chosen { name: name.into(), bytes }
}

fn jobs(sorted: Sorted) -> Vec<Job> {
    match sorted {
        Sorted::Signed(jobs) => jobs,
        Sorted::Scans(_) => panic!("sorted as scans"),
    }
}

#[test]
fn files_with_no_signature_among_them_are_scans() {
    let Sorted::Scans(scans) = sort(vec![chosen("a.png", vec![0x89, b'P']), chosen("b.pdf", b"%PDF".to_vec())]) else {
        panic!("sorted as signed files");
    };
    assert_eq!(scans, [vec![0x89, b'P'], b"%PDF".to_vec()]);
}

#[test]
fn a_signature_is_matched_with_its_file_by_name() {
    let jobs = jobs(sort(vec![
        chosen("other.txt", b"other".to_vec()),
        chosen("letter.txt.p7s", fixture("rsa-sha256.p7s")),
        chosen("letter.txt", fixture("letter.txt")),
    ]));
    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0].name, "letter.txt.p7s");
    assert_eq!(jobs[0].content.as_deref(), Some(&fixture("letter.txt")[..]));
}

#[test]
fn one_signature_and_one_file_belong_together_whatever_their_names() {
    let jobs =
        jobs(sort(vec![chosen("signature.p7s", fixture("rsa-sha256.p7s")), chosen("scan.pdf", fixture("letter.txt"))]));
    assert_eq!(jobs[0].content.as_deref(), Some(&fixture("letter.txt")[..]));
}

#[test]
fn a_signature_among_several_files_takes_none_it_cannot_name() {
    let jobs = jobs(sort(vec![
        chosen("signature.p7s", fixture("rsa-sha256.p7s")),
        chosen("a.txt", b"a".to_vec()),
        chosen("b.txt", b"b".to_vec()),
    ]));
    assert_eq!(jobs[0].content, None);
    let two = jobs_of_two();
    assert!(two.iter().all(|job| job.content.is_none()));
}

fn jobs_of_two() -> Vec<Job> {
    jobs(sort(vec![
        chosen("one.p7s", fixture("rsa-sha256.p7s")),
        chosen("two.p7s", fixture("ec256-sha256.p7s")),
        chosen("letter.txt", fixture("letter.txt")),
    ]))
}

#[test]
fn a_name_that_tries_tricks_is_shown_as_one_plain_line() {
    let jobs = jobs(sort(vec![chosen("evil\u{202e}s7p.exe\n.p7m", fixture("ec256-attached.p7m"))]));
    assert_eq!(jobs[0].name, "evils7p.exe .p7m");
}

fn answers(jobs: &[Job]) -> Vec<pm_light_core::service::proofs::SignedAnswer> {
    jobs.iter().map(|job| signed::check(&job.signature, job.content.as_deref())).collect()
}

fn cards_of(files: Vec<Chosen>) -> Vec<Card> {
    let jobs = jobs(sort(files));
    signed_cards(&say, &moment, &jobs, &answers(&jobs), 1_800_000_000)
}

fn fact<'a>(card: &'a Card, label: &str) -> Option<&'a str> {
    card.facts.iter().find(|(name, _, _)| name == label).map(|(_, value, _)| value.as_str())
}

#[test]
fn an_intact_signature_says_who_signed_and_what_is_not_known() {
    let cards = cards_of(vec![
        chosen("letter.txt.p7s", fixture("rsa-sha256.p7s")),
        chosen("letter.txt", fixture("letter.txt")),
    ]);
    let [card] = cards.as_slice() else { panic!("{cards:?}") };
    assert_eq!((card.tone, card.badge.as_str(), card.headline.as_str()), ("good", "check.intact", "signed by Ann rsa"));
    assert_eq!(fact(card, "check.file"), Some("letter.txt.p7s"));
    assert_eq!(fact(card, "check.signer"), Some("Ann rsa"));
    assert_eq!(fact(card, "check.address"), Some("ann.rsa@example.org"));
    assert_eq!(fact(card, "tabs.groupOrganization"), Some("Sample Signers"));
    assert_eq!(fact(card, "check.issuer"), Some("Sample Root"));
    assert_eq!(fact(card, "check.key"), Some("RSA 2048"));
    assert!(fact(card, "check.signedOn").unwrap().ends_with(" by their clock"));
    assert!(fact(card, "check.valid").unwrap().contains(".."));
    assert_eq!(card.facts.iter().find(|(name, _, _)| name == "check.fingerprint").map(|fact| fact.2), Some(true));
    let fingerprint = fact(card, "check.fingerprint").unwrap();
    assert_eq!(fingerprint.split(' ').count(), 16);
    assert!(fingerprint.split(' ').all(|group| group.len() == 4 && group.chars().all(|c| c.is_ascii_hexdigit())));
    assert_eq!(card.notes, ["check.untrusted"]);
}

#[test]
fn a_changed_file_and_a_forgery_are_bad_news() {
    let changed =
        cards_of(vec![chosen("a.p7s", fixture("rsa-sha256.p7s")), chosen("a", fixture("letter-changed.txt"))]);
    assert_eq!((changed[0].tone, changed[0].headline.as_str()), ("bad", "changed after Ann rsa"));
    let forged =
        cards_of(vec![chosen("a.p7s", fixture("rsa-no-attributes.p7s")), chosen("a", fixture("letter-changed.txt"))]);
    assert_eq!((forged[0].tone, forged[0].badge.as_str()), ("bad", "check.forged"));
}

#[test]
fn what_was_not_checked_says_why() {
    let cases = [
        ("rsa-sha1.p7s", "check.weakHash"),
        ("weak-rsa.p7s", "check.weakKey"),
        ("rsa-no-certificates.p7s", "check.noCertificate"),
    ];
    for (name, headline) in cases {
        let cards = cards_of(vec![chosen(name, fixture(name)), chosen("letter.txt", fixture("letter.txt"))]);
        assert_eq!((cards[0].tone, cards[0].headline.as_str()), ("caution", headline), "{name}");
    }
    let unnamed =
        cards_of(vec![chosen("x.p7s", fixture("rsa-no-certificates.p7s")), chosen("l", fixture("letter.txt"))]);
    assert_eq!(fact(&unnamed[0], "check.signer"), None);
    assert!(unnamed[0].notes.is_empty());
}

#[test]
fn a_signed_pdf_is_a_signature_of_itself_and_one_without_is_a_scan() {
    let jobs = jobs(sort(vec![chosen("contract.pdf", fixture("pdf-signed.pdf"))]));
    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0].content, None);
    let Sorted::Scans(scans) = sort(vec![chosen("printout.pdf", fixture("pdf-unsigned.pdf"))]) else {
        panic!("an unsigned PDF sorted as a signed file");
    };
    assert_eq!(scans.len(), 1);
}

#[test]
fn each_signature_of_a_pdf_says_which_it_is_and_what_came_after_it() {
    let cards = cards_of(vec![chosen("contract.pdf", fixture("pdf-two-signers.pdf"))]);
    let [first, second] = cards.as_slice() else { panic!("{cards:?}") };
    assert_eq!((first.tone, first.headline.as_str()), ("good", "signed by Ann Example"));
    assert_eq!(fact(first, "check.inPdf"), Some("1/2"));
    assert_eq!(first.notes, ["check.addedAfter", "check.untrusted"]);
    assert_eq!((second.tone, second.headline.as_str()), ("good", "signed by Bob Example"));
    assert_eq!(fact(second, "check.inPdf"), Some("2/2"));
    assert_eq!(second.notes, ["check.untrusted"]);
    let changed = cards_of(vec![chosen("contract.pdf", fixture("pdf-changed.pdf"))]);
    assert_eq!((changed[0].tone, changed[0].headline.as_str()), ("bad", "changed after Ann Example"));
}

#[test]
fn a_signature_in_a_pdf_that_is_not_checked_says_why() {
    let digest = cards_of(vec![chosen("old.pdf", fixture("pdf-sha1-digest.pdf"))]);
    assert_eq!((digest[0].tone, digest[0].headline.as_str()), ("caution", "check.notOfFile"));
    assert_eq!(fact(&digest[0], "check.inPdf"), Some("1/1"));
    let mut broken = fixture("pdf-signed.pdf");
    broken.extend(b"\n/ByteRange [1 2 3 4]\n");
    let cards = cards_of(vec![chosen("broken.pdf", broken)]);
    assert_eq!((cards[1].tone, cards[1].headline.as_str()), ("caution", "check.unreadableSignature"));
    assert_eq!(fact(&cards[1], "check.inPdf"), Some("2/2"));
    assert!(cards[1].notes.is_empty());
}

#[test]
fn every_signer_has_a_card_of_their_own() {
    let cards =
        cards_of(vec![chosen("two.p7s", fixture("two-signers.p7s")), chosen("letter.txt", fixture("letter.txt"))]);
    assert_eq!(cards.len(), 2);
    assert!(cards.iter().all(|card| card.tone == "good"));
}

#[test]
fn certificates_out_of_their_time_or_vouching_falsely_are_pointed_out() {
    let expired = cards_of(vec![chosen("e.p7s", fixture("expired.p7s")), chosen("l", fixture("letter.txt"))]);
    assert!(expired[0].notes.contains(&"check.notValidThen".to_string()));
    let impostor =
        cards_of(vec![chosen("i.p7s", fixture("rsa-impostor-issuer.p7s")), chosen("l", fixture("letter.txt"))]);
    assert!(impostor[0].notes.contains(&"check.issuerFalse".to_string()));
    let own = cards_of(vec![chosen("s.p7s", fixture("signers-8.p7s")), chosen("l", fixture("letter.txt"))]);
    assert!(own[0].notes.contains(&"check.selfSigned".to_string()));
    // Without a signing time the certificate is held to today.
    let bare = cards_of(vec![chosen("b.p7s", fixture("rsa-no-attributes.p7s")), chosen("l", fixture("letter.txt"))]);
    assert!(!bare[0].notes.contains(&"check.notValidNow".to_string()));
    let jobs = jobs(sort(vec![chosen("b.p7s", fixture("rsa-no-attributes.p7s")), chosen("l", fixture("letter.txt"))]));
    let late = signed_cards(&say, &moment, &jobs, &answers(&jobs), i64::MAX);
    assert!(late[0].notes.contains(&"check.notValidNow".to_string()));
}

#[test]
fn a_signed_mail_shows_its_sender_and_says_when_it_is_not_the_certificates() {
    let cards = cards_of(vec![chosen("m.eml", fixture("smime-detached.eml"))]);
    assert_eq!(fact(&cards[0], "check.sender"), Some("ann.rsa@example.org"));
    assert!(!cards[0].notes.contains(&"check.otherSender".to_string()));
    let mail = String::from_utf8(fixture("smime-detached.eml")).unwrap().replacen("ann.rsa@", "someone@", 1);
    let other = cards_of(vec![chosen("m.eml", mail.into_bytes())]);
    assert!(other[0].notes.contains(&"check.otherSender".to_string()));
}

#[test]
fn a_file_that_cannot_be_checked_gets_a_card_that_says_why() {
    let cards = cards_of(vec![chosen("lonely.p7s", fixture("rsa-sha256.p7s"))]);
    let [card] = cards.as_slice() else { panic!("{cards:?}") };
    assert_eq!((card.tone, card.headline.as_str()), ("caution", "check.noContent"));
    assert_eq!(fact(card, "check.file"), Some("lonely.p7s"));
}

#[test]
fn every_failure_has_words() {
    let failures = [
        Failure::TooLarge,
        Failure::Unreadable,
        Failure::NotSigned,
        Failure::Encrypted,
        Failure::NoContent,
        Failure::NoSigners,
        Failure::TooManySigners,
        Failure::TooManyCertificates,
        Failure::NotSignedMail,
    ];
    let keys: std::collections::HashSet<_> = failures.into_iter().map(failure_key).collect();
    assert_eq!(keys.len(), failures.len());
}

fn mail() -> SealedMail {
    SealedMail {
        signer: "ann@example.org".into(),
        sealed_at: 0,
        sender: "ann@example.org".into(),
        recipients: vec![],
        date: 5_000,
        subject: "Hello".into(),
        text: "The text".into(),
        attachments: vec![],
    }
}

fn sheet(seal: SealCheck, print: Option<PrintCheck>) -> Vec<Card> {
    sheet_cards(&say, &|at| format!("@{at}"), &SheetReport { seal, print, sheets: vec![] })
}

#[test]
fn a_genuine_seal_shows_the_sealed_mail_to_compare() {
    let cards = sheet(SealCheck::Genuine { mail: Box::new(mail()) }, None);
    let [card] = cards.as_slice() else { panic!("{cards:?}") };
    assert_eq!((card.tone, card.headline.as_str()), ("good", "genuine by ann@example.org"));
    assert_eq!(fact(card, "details.date"), Some("@5000"));
    assert_eq!(fact(card, "compose.subject"), Some("Hello"));
    assert_eq!(card.text, "The text");
    assert_eq!(card.notes, ["printCheck.compare"]);
}

#[test]
fn every_kind_of_seal_has_its_card() {
    let tone = |seal: SealCheck| sheet(seal, None)[0].tone;
    assert_eq!(tone(SealCheck::Forged { signer: "a".into() }), "bad");
    assert_eq!(tone(SealCheck::Damaged), "caution");
    assert_eq!(tone(SealCheck::NoKey { signer: "a".into() }), "caution");
    assert_eq!(tone(SealCheck::NoSignature { parts: 2 }), "caution");
    let incomplete = sheet(SealCheck::Incomplete { signer: "a".into(), have: 3, need: 5 }, None);
    assert_eq!(incomplete[0].notes, ["3 of 5"]);
    assert_eq!(sheet(SealCheck::Nothing, None)[0].headline, "printCheck.nothing");
}

#[test]
fn the_check_code_adds_a_card_of_its_own() {
    let matches = PrintCheck::Matches { sender: String::new(), subject: String::new(), date: 0, text: String::new() };
    let differs = PrintCheck::Differs { sender: String::new(), subject: String::new(), date: 0, text: String::new() };
    assert_eq!(sheet(SealCheck::Nothing, Some(matches))[0].tone, "good");
    assert_eq!(sheet(SealCheck::Nothing, Some(differs))[0].tone, "bad");
    assert_eq!(sheet(SealCheck::Nothing, Some(PrintCheck::Unknown))[0].tone, "caution");
    assert_eq!(sheet(SealCheck::Nothing, Some(PrintCheck::Unreadable))[0].headline, "printCheck.nothing");
    let both = sheet(SealCheck::Genuine { mail: Box::new(mail()) }, Some(PrintCheck::Unknown));
    assert_eq!(both.len(), 2);
}
