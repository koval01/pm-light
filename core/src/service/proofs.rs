//! Proofs on paper and in files: the codes a printout gets, and what the codes of a sheet or a signed file say.

use super::{Error, Message, Result, Serialize, Service, now_seconds, on_worker, to_text};
use crate::{
    print::{Codes, PrintLabels, PrintOptions},
    proofs::{
        codes::{self, SealSheet},
        scan,
        seal::{self, Assembly, SealedMail},
        signed,
    },
};

/// What a check code says about a sheet of paper.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "result")]
pub enum PrintCheck {
    /// Not a code this app printed.
    Unreadable,
    /// This account holds no such message.
    Unknown,
    /// The code is genuine and the message unchanged. Nothing is known about the paper itself,
    /// so `text` goes with it, for a person to compare with the sheet.
    Matches { sender: String, subject: String, date: u64, text: String },
    /// The message exists, and it no longer says what was printed.
    Differs { sender: String, subject: String, date: u64, text: String },
}

/// What one signed file says, or why it could not be read.
pub type SignedAnswer = std::result::Result<signed::Report, signed::Failure>;

/// What the codes on a sheet add up to. Only a signature that holds says anything about the data,
/// and even then it speaks for the seal, and not for the paper next to it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "result")]
pub enum SealCheck {
    Nothing,
    /// Pieces of the text, and no code with a signature to tie them to.
    NoSignature {
        parts: usize,
    },
    /// The signature holds, and part of the text could not be read.
    Incomplete {
        signer: String,
        have: usize,
        need: usize,
    },
    Damaged,
    /// Proton knows no key for the address named as the signer.
    NoKey {
        signer: String,
    },
    /// That address did not sign this. Nothing in the code can be believed, so none of it is shown.
    Forged {
        signer: String,
    },
    Genuine {
        mail: Box<SealedMail>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SheetReport {
    pub seal: SealCheck,
    /// The simple code, when a sheet carries one.
    pub print: Option<PrintCheck>,
    /// The sheets themselves, to lay beside the sealed text.
    pub sheets: Vec<String>,
}

impl Service {
    fn seal_of(&self, message: &Message) -> Result<SealSheet> {
        let address_id = message.address_id.clone();
        let signer = self
            .addresses
            .read()
            .iter()
            .find(|address| address.id == address_id)
            .map(|address| address.email.clone())
            .ok_or_else(|| Error::other("This message's address has no key here"))?;
        let fingerprint = self
            .crypto
            .key_fingerprints()
            .into_iter()
            .find(|key| key.primary && key.address_id.as_deref() == Some(address_id.as_str()))
            .map_or_default(|key| key.fingerprint);
        let mail = SealedMail {
            signer: signer.clone(),
            sealed_at: now_seconds().saturating_mul(1000),
            sender: message.meta.from.email.clone(),
            recipients: message.meta.to.iter().chain(&message.cc).map(|to| to.email.clone()).collect(),
            date: message.meta.date,
            subject: message.meta.subject.clone(),
            text: to_text(&message.safe_body),
            attachments: message.attachments.iter().map(|file| file.name.clone()).collect(),
        };
        let seal = seal::pack(&mail, |text| self.crypto.clearsign(text, &address_id))?;
        Ok(SealSheet { seal, signer, fingerprint })
    }

    /// The codes asked for with this message. A seal takes the keys, so without them nothing is printed at all.
    pub(super) fn codes_of(&self, message: &Message, options: &PrintOptions, labels: &PrintLabels) -> Result<Codes> {
        Ok(Codes {
            beside_heading: if options.check_code { codes::check_code_image(message) } else { String::new() },
            last_sheets: if options.seal { codes::seal_sheet(&self.seal_of(message)?, labels) } else { String::new() },
        })
    }

    async fn check_seal(&self, codes: &[String]) -> SealCheck {
        let Some(armored) = seal::signed_code(codes) else {
            let parts = codes.iter().filter(|code| seal::is_text_code(code)).count();
            return if parts > 0 { SealCheck::NoSignature { parts } } else { SealCheck::Nothing };
        };
        let Some(signer) = seal::claimed_signer(codes) else { return SealCheck::Damaged };
        let keys = self.sender_keys_of(&signer).await;
        if keys.is_empty() {
            return SealCheck::NoKey { signer };
        }
        let Some(verified) = self.crypto.clearsigned_text(armored, &keys) else {
            log::warn!("a seal's signature did not hold");
            return SealCheck::Forged { signer };
        };
        match seal::assemble(&verified, codes) {
            Assembly::Incomplete { have, need } => SealCheck::Incomplete { signer, have, need },
            Assembly::Damaged => SealCheck::Damaged,
            Assembly::Complete(mail) => SealCheck::Genuine { mail },
        }
    }

    /// Whatever codes were read or pasted, with the pictures they came from.
    pub async fn check_sheets(&self, codes: Vec<String>, sheets: Vec<String>) -> Result<SheetReport> {
        let print = match codes.iter().find(|code| codes::parse_check_code(code).is_some()) {
            Some(code) => Some(self.check_print(code).await?),
            None => None,
        };
        Ok(SheetReport { seal: self.check_seal(&codes).await, print, sheets })
    }

    /// Scans are decoded off the async runtime, one file failing does not lose the others.
    pub async fn check_scans(&self, files: Vec<Vec<u8>>) -> Result<SheetReport> {
        let read = on_worker(move || {
            let mut codes = Vec::new();
            let mut sheets = Vec::new();
            let mut unreadable = 0;
            for file in &files {
                match scan::read_sheets(file) {
                    Ok((found, pictures)) => {
                        for code in found {
                            if !codes.contains(&code) {
                                codes.push(code);
                            }
                        }
                        sheets.extend(pictures);
                    }
                    Err(_) => unreadable += 1,
                }
            }
            if sheets.is_empty() && unreadable > 0 {
                return Err(Error::UnreadableScan);
            }
            Ok((codes, sheets))
        });
        let (codes, sheets) = read.await?;
        log::info!("read {} codes from {} scans", codes.len(), sheets.len());
        self.check_sheets(codes, sheets).await
    }

    /// Checks signed files on a worker: each a signature, with the file it signs when the two are kept apart. A file
    /// that is no signature gets its failure; the others are checked all the same.
    pub async fn check_signed(&self, files: Vec<(Vec<u8>, Option<Vec<u8>>)>) -> Result<Vec<SignedAnswer>> {
        let answers = on_worker(move || {
            Ok(files
                .iter()
                .map(|(signature, content)| signed::check(signature, content.as_deref()))
                .collect::<Vec<_>>())
        })
        .await?;
        let reports: Vec<_> = answers.iter().filter_map(|answer| answer.as_ref().ok()).collect();
        let signers: usize = reports.iter().map(|report| report.signers.len()).sum();
        let intact = reports
            .iter()
            .flat_map(|report| &report.signers)
            .filter(|signer| signer.verdict == signed::Verdict::Intact)
            .count();
        log::info!(
            "checked {} signed files: {} unreadable, {signers} signers, {intact} intact",
            answers.len(),
            answers.len() - reports.len()
        );
        Ok(answers)
    }

    /// Compares a code from paper with the message in the mailbox. A code cannot see what is written
    /// next to it, so a sheet edited by hand still has a good code: the original goes to the screen.
    pub async fn check_print(&self, code: &str) -> Result<PrintCheck> {
        let Some((id, printed)) = codes::parse_check_code(code) else { return Ok(PrintCheck::Unreadable) };
        let message = match self.message(id).await {
            Ok(message) => message,
            Err(Error::Api { status: 404 | 422, .. }) => return Ok(PrintCheck::Unknown),
            Err(error) => return Err(error),
        };
        let (sender, subject) = (message.meta.from.email.clone(), message.meta.subject.clone());
        let (date, text) = (message.meta.date, to_text(&message.safe_body));
        Ok(if codes::fingerprint(&message) == printed {
            PrintCheck::Matches { sender, subject, date, text }
        } else {
            PrintCheck::Differs { sender, subject, date, text }
        })
    }
}

#[cfg(test)]
mod tests;
