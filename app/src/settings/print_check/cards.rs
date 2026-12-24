//! What the page shows, put together from what the core found, apart from the window so that tests can read it.
//! Every text comes through `say`, by key; names from files and certificates are shown as one line each.

use pm_light_core::{
    proofs::{
        seal::SealedMail,
        signed::{self, Failure, Holder, Report, Unsupported, Verdict, Vouched},
    },
    safety::shown_line,
    service::proofs::{PrintCheck, SealCheck, SheetReport, SignedAnswer},
};

const LONGEST_NAME: usize = 80;

/// One answer, as `CheckCard` draws it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Card {
    pub tone: &'static str,
    pub badge: String,
    pub headline: String,
    pub facts: Vec<(String, String, bool)>,
    pub text: String,
    pub notes: Vec<String>,
}

/// A chosen file, by its name and bytes.
pub struct Chosen {
    pub name: String,
    pub bytes: Vec<u8>,
}

/// What was chosen comes to one kind of check: scans of a printout, or signatures with what they sign.
pub enum Sorted {
    Scans(Vec<Vec<u8>>),
    Signed(Vec<Job>),
}

pub struct Job {
    pub name: String,
    pub signature: Vec<u8>,
    pub content: Option<Vec<u8>>,
}

/// Sorts what was chosen. When any file is a signature the rest are what the signatures sign, matched by name
/// (`letter.pdf.p7s` signs `letter.pdf`), or the one other file when there is one signature and one file.
#[must_use]
pub fn sort(files: Vec<Chosen>) -> Sorted {
    let (signatures, others): (Vec<_>, Vec<_>) = files.into_iter().partition(|file| signed::is_signature(&file.bytes));
    if signatures.is_empty() {
        return Sorted::Scans(others.into_iter().map(|file| file.bytes).collect());
    }
    let alone = signatures.len() == 1 && others.len() == 1;
    Sorted::Signed(
        signatures
            .into_iter()
            .map(|signature| {
                let stem = signature.name.rsplit_once('.').map_or(signature.name.as_str(), |(stem, _)| stem);
                let content = others
                    .iter()
                    .find(|other| other.name == stem)
                    .or_else(|| others.first().filter(|_| alone))
                    .map(|other| other.bytes.clone());
                Job { name: shown_line(&signature.name, LONGEST_NAME), signature: signature.bytes, content }
            })
            .collect(),
    )
}

fn fill(text: String, values: &[(&str, &str)]) -> String {
    values.iter().fold(text, |text, (name, value)| text.replace(&format!("{{{name}}}"), value))
}

/// The cards of signed files, one for each signer, or one for a file that could not be checked.
pub fn signed_cards(
    say: &impl Fn(&str) -> String,
    moment: &impl Fn(i64) -> String,
    jobs: &[Job],
    answers: &[SignedAnswer],
    now: i64,
) -> Vec<Card> {
    let mut cards = Vec::new();
    for (job, answer) in jobs.iter().zip(answers) {
        let file = (say("check.file"), job.name.clone(), false);
        match answer {
            Ok(report) => {
                cards.extend(report.signers.iter().map(|signer| signer_card(say, moment, &file, report, signer, now)));
            }
            Err(failure) => cards.push(Card {
                tone: "caution",
                badge: say("check.notChecked"),
                headline: say(failure_key(*failure)),
                facts: vec![file],
                ..Card::default()
            }),
        }
    }
    cards
}

#[must_use]
pub const fn failure_key(failure: Failure) -> &'static str {
    match failure {
        Failure::TooLarge => "check.tooLarge",
        Failure::Unreadable => "check.unreadable",
        Failure::NotSigned => "check.notSigned",
        Failure::Encrypted => "check.encrypted",
        Failure::NoContent => "check.noContent",
        Failure::NoSigners => "check.noSigners",
        Failure::TooManySigners => "check.tooManySigners",
        Failure::TooManyCertificates => "check.tooManyCertificates",
        Failure::NotSignedMail => "check.notSignedMail",
    }
}

fn signer_card(
    say: &impl Fn(&str) -> String,
    moment: &impl Fn(i64) -> String,
    file: &(String, String, bool),
    report: &Report,
    signer: &signed::Signer,
    now: i64,
) -> Card {
    let holder = signer.holder.as_ref();
    let who = holder
        .and_then(|holder| holder.name.clone().or_else(|| holder.email.clone()))
        .unwrap_or_else(|| say("check.someone"));
    let (tone, badge, headline) = match signer.verdict {
        Verdict::Intact => ("good", say("check.intact"), fill(say("check.signedBy"), &[("signer", &who)])),
        Verdict::Changed => ("bad", say("check.changed"), fill(say("check.changedAfter"), &[("signer", &who)])),
        Verdict::Forged => ("bad", say("check.forged"), say("check.forgedHeadline")),
        Verdict::Unsupported(why) => ("caution", say("check.notChecked"), say(unsupported_key(why))),
    };
    let mut facts = vec![file.clone()];
    if let Some(place) = signer.in_pdf {
        let (number, count) = (place.number.to_string(), place.of.to_string());
        facts.push((
            say("check.inPdf"),
            fill(say("check.signatureOf"), &[("number", &number), ("count", &count)]),
            false,
        ));
    }
    if let Some(holder) = holder {
        facts.extend(holder_facts(say, moment, holder));
    }
    if let Some(at) = signer.signed_at {
        facts.push((say("check.signedOn"), fill(say("check.signerClock"), &[("moment", &moment(at))]), false));
    }
    if let Some(sender) = &report.sender {
        facts.push((say("check.sender"), sender.clone(), false));
    }
    if let Some(holder) = holder {
        facts.push((say("check.fingerprint"), grouped(&holder.fingerprint), true));
    }
    Card { tone, badge, headline, facts, text: String::new(), notes: signer_notes(say, report, signer, now) }
}

/// A fingerprint in groups of four, as OpenPGP tools show one, so that it breaks between groups and reads aloud.
fn grouped(fingerprint: &str) -> String {
    let hex: Vec<char> = fingerprint.chars().filter(char::is_ascii_hexdigit).collect();
    hex.chunks(4).map(|group| group.iter().collect::<String>()).collect::<Vec<_>>().join(" ")
}

const fn unsupported_key(why: Unsupported) -> &'static str {
    match why {
        Unsupported::WeakHash => "check.weakHash",
        Unsupported::WeakKey => "check.weakKey",
        Unsupported::Algorithm => "check.algorithm",
        Unsupported::Key => "check.keyKind",
        Unsupported::NoCertificate => "check.noCertificate",
        Unsupported::Unreadable => "check.unreadableSignature",
        Unsupported::NotOfFile => "check.notOfFile",
    }
}

fn holder_facts(
    say: &impl Fn(&str) -> String,
    moment: &impl Fn(i64) -> String,
    holder: &Holder,
) -> Vec<(String, String, bool)> {
    let named = [
        ("check.signer", &holder.name),
        ("check.address", &holder.email),
        ("tabs.groupOrganization", &holder.organization),
        ("check.issuer", &holder.issuer),
    ];
    let mut facts: Vec<_> = named
        .into_iter()
        .filter_map(|(key, value)| value.as_ref().map(|value| (say(key), value.clone(), false)))
        .collect();
    if let (Some(from), Some(until)) = (holder.valid_from, holder.valid_until) {
        let range = fill(say("check.validRange"), &[("from", &moment(from)), ("until", &moment(until))]);
        facts.push((say("check.valid"), range, false));
    }
    if let Some(key) = &holder.key {
        facts.push((say("check.key"), key.clone(), false));
    }
    facts
}

fn signer_notes(say: &impl Fn(&str) -> String, report: &Report, signer: &signed::Signer, now: i64) -> Vec<String> {
    let mut notes = Vec::new();
    if signer.in_pdf.is_some_and(|place| place.added_after) {
        notes.push(say("check.addedAfter"));
    }
    let Some(holder) = &signer.holder else { return notes };
    match signer.signed_at {
        Some(at) if !holder.valid_at(at) => notes.push(say("check.notValidThen")),
        None if !holder.valid_at(now) => notes.push(say("check.notValidNow")),
        _ => {}
    }
    match holder.vouched {
        Vouched::ByItself => notes.push(say("check.selfSigned")),
        Vouched::Falsely => notes.push(say("check.issuerFalse")),
        Vouched::ByIncludedIssuer | Vouched::Unknown => {}
    }
    if let (Some(sender), Some(email)) = (&report.sender, &holder.email)
        && !sender.to_lowercase().contains(&email.to_lowercase())
    {
        notes.push(say("check.otherSender"));
    }
    notes.push(say("check.untrusted"));
    notes
}

/// The cards of a printout: the seal on its sheets, and the check code beside the mail.
pub fn sheet_cards(say: &impl Fn(&str) -> String, moment: &impl Fn(u64) -> String, report: &SheetReport) -> Vec<Card> {
    let mut cards = Vec::new();
    cards.extend(seal_card(say, moment, &report.seal));
    cards.extend(report.print.as_ref().and_then(|check| code_card(say, check)));
    if cards.is_empty() {
        cards.push(Card {
            tone: "caution",
            badge: say("check.notChecked"),
            headline: say("printCheck.nothing"),
            ..Card::default()
        });
    }
    cards
}

fn sealed(say: &impl Fn(&str) -> String, moment: &impl Fn(u64) -> String, mail: &SealedMail) -> Card {
    Card {
        tone: "good",
        badge: say("check.genuine"),
        headline: fill(say("printCheck.genuine"), &[("signer", &mail.signer)]),
        facts: vec![
            (say("details.from"), mail.sender.clone(), false),
            (say("details.date"), moment(mail.date), false),
            (say("compose.subject"), mail.subject.clone(), false),
        ],
        text: mail.text.clone(),
        notes: vec![say("printCheck.compare")],
    }
}

fn seal_card(say: &impl Fn(&str) -> String, moment: &impl Fn(u64) -> String, check: &SealCheck) -> Option<Card> {
    let caution =
        |badge: &str, headline: String| Card { tone: "caution", badge: say(badge), headline, ..Card::default() };
    Some(match check {
        SealCheck::Nothing => return None,
        SealCheck::Incomplete { signer, have, need } => Card {
            notes: vec![fill(
                say("printCheck.incomplete"),
                &[("have", &have.to_string()), ("need", &need.to_string())],
            )],
            ..caution("check.incomplete", fill(say("printCheck.genuine"), &[("signer", signer)]))
        },
        SealCheck::NoSignature { .. } => caution("check.notChecked", say("printCheck.noSignature")),
        SealCheck::Damaged => caution("check.notChecked", say("printCheck.damaged")),
        SealCheck::NoKey { signer } => {
            caution("check.notChecked", fill(say("printCheck.noKey"), &[("signer", signer)]))
        }
        SealCheck::Forged { signer } => Card {
            tone: "bad",
            badge: say("check.forged"),
            headline: fill(say("printCheck.forged"), &[("signer", signer)]),
            ..Card::default()
        },
        SealCheck::Genuine { mail } => sealed(say, moment, mail),
    })
}

fn code_card(say: &impl Fn(&str) -> String, check: &PrintCheck) -> Option<Card> {
    let (tone, badge, headline) = match check {
        PrintCheck::Unreadable => return None,
        PrintCheck::Unknown => ("caution", "check.notChecked", "printCheck.unknown"),
        PrintCheck::Matches { .. } => ("good", "check.genuine", "printCheck.matches"),
        PrintCheck::Differs { .. } => ("bad", "check.changed", "printCheck.differs"),
    };
    Some(Card { tone, badge: say(badge), headline: say(headline), ..Card::default() })
}

#[cfg(test)]
mod tests;
