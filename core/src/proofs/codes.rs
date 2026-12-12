//! The codes a printout carries: the simple one beside the heading, which ties a sheet to a message of this account,
//! and the sheets of a seal. `print.rs` sets them on the page as they come from here.

use super::seal::Seal;
use crate::{
    model::Message,
    print::{MM_ON_PAPER, PrintLabels},
    text::escape,
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use qrcode::{EcLevel, QrCode, render::svg};
use sha2::{Digest, Sha256};
use std::fmt::Write;
use url::form_urlencoded;

/// Printed size of the check code. It floats beside the heading, so the mail itself does not move.
const CODE_MM: f64 = 24.0;
/// The signed code, large enough for a phone to read from a desk.
const SIGNED_CODE_MM: f64 = 110.0;
/// A code holding more of the text, which a 300 dpi scan reads well.
const TEXT_CODE_MM: f64 = 72.0;
const CODES_ON_A_SHEET: usize = 6;
/// Where anyone can get a Proton address's public key, with no account.
const KEY_ADDRESS: &str = "https://api.protonmail.ch/pks/lookup?op=get&search=";
const CODE_PREFIX: &str = "PML1";
const FINGERPRINT_CONTEXT: &[u8] = b"proton-mail-light print 1\0";
/// Longer than any Proton id, so a pasted page of text is refused before anything is asked.
const LONGEST_ID: usize = 200;

/// How the codes lie on the page, beside the rules of `print.rs`.
pub const STYLE: &str = "\
    .check-code{float:right;margin:0 0 2mm 4mm}\
    .seal-sheet{break-before:page}\
    .seal-sheet h2{font-size:13pt;margin:0 0 2mm}\
    .seal-sheet p{font-size:9pt;margin:0 0 3mm}\
    .seal-sheet>svg{display:block;margin:0 0 3mm}\
    .seal-key{font-size:8pt;line-height:1.4;overflow-wrap:anywhere}\
    .seal-codes{display:grid;grid-template-columns:repeat(2,max-content);gap:4mm 6mm;justify-content:start}\
    .seal-page{break-before:page}\
    .seal-copy{grid-template-columns:max-content;justify-content:end}\
    .seal-cell{margin:0;break-inside:avoid}\
    .seal-cell svg{display:block}\
    .seal-cell figcaption{font-size:8pt;text-align:center}\
    .seal-key{overflow-wrap:anywhere}";

/// What a person needs to check a seal without this app.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SealSheet {
    pub seal: Seal,
    pub signer: String,
    pub fingerprint: String,
}

/// What a printed message says, in a form that nothing can blur: every part is counted by length,
/// so moving text from one field to the next changes the result.
#[must_use]
pub fn fingerprint(m: &Message) -> String {
    let mut hash = Sha256::new();
    hash.update(FINGERPRINT_CONTEXT);
    let mut part = |bytes: &[u8]| {
        hash.update((bytes.len() as u64).to_le_bytes());
        hash.update(bytes);
    };
    part(m.meta.from.email.as_bytes());
    for person in m.meta.to.iter().chain(&m.cc) {
        part(person.email.as_bytes());
    }
    part(&m.meta.date.to_le_bytes());
    part(m.meta.subject.as_bytes());
    part(m.body.as_bytes());
    for file in &m.attachments {
        part(file.name.as_bytes());
        part(&file.size.to_le_bytes());
    }
    URL_SAFE_NO_PAD.encode(hash.finalize())
}

#[must_use]
pub fn check_code(m: &Message) -> String {
    format!("{CODE_PREFIX}.{}.{}", m.meta.id, fingerprint(m))
}

/// What a scanned code holds, or nothing if it is not one of ours. It may be anything: the id goes
/// into a request, so only the characters of a Proton id get through.
#[must_use]
pub fn parse_check_code(code: &str) -> Option<(&str, &str)> {
    let mut parts = code.trim().split('.');
    let (prefix, id, fingerprint) = (parts.next()?, parts.next()?, parts.next()?);
    let id_is_clean = |id: &str| {
        !id.is_empty()
            && id.len() <= LONGEST_ID
            && id.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'=' | b'+' | b'/'))
    };
    (prefix == CODE_PREFIX && parts.next().is_none() && id_is_clean(id) && !fingerprint.is_empty())
        .then_some((id, fingerprint))
}

fn code_image(text: &str, size_mm: f64, level: EcLevel) -> String {
    let Ok(code) = QrCode::with_error_correction_level(text, level) else { return String::new() };
    let svg = code.render::<svg::Color<'_>>().quiet_zone(true).build();
    let size = size_mm / MM_ON_PAPER;
    // An XML declaration comes first, which HTML has no place for. Its attributes differ between versions of the crate.
    let drawing = svg.find("<svg ").and_then(|at| svg.get(at..)).unwrap_or_default();
    drawing.replacen("<svg ", &format!(r#"<svg style="width:{size:.2}mm;height:{size:.2}mm" "#), 1)
}

#[must_use]
pub fn check_code_image(m: &Message) -> String {
    format!(r#"<div class="check-code">{}</div>"#, code_image(&check_code(m), CODE_MM, EcLevel::M))
}

#[must_use]
pub fn seal_sheet(sheet: &SealSheet, labels: &PrintLabels) -> String {
    let total = sheet.seal.text_codes.len();
    let cell = |code: &str, caption: String| {
        let image = code_image(code, TEXT_CODE_MM, EcLevel::Q);
        format!(r#"<figure class="seal-cell">{image}<figcaption>{caption}</figcaption></figure>"#)
    };
    let cells: Vec<String> = sheet
        .seal
        .text_codes
        .iter()
        .enumerate()
        .map(|(index, code)| cell(code, format!("{}/{total}", index + 1)))
        .collect();
    // Whole sheets of them: WebKit cuts a code in two where a grid runs off the end of a page.
    let more = cells.chunks(CODES_ON_A_SHEET).fold(String::new(), |mut more, sheet_of_codes| {
        // Writing to a String cannot fail.
        let _ = write!(more, r#"<div class="seal-codes seal-page">{}</div>"#, sheet_of_codes.concat());
        more
    });
    // On the other side of the sheet: a streak down the paper cannot take both.
    let copy = format!(r#"<div class="seal-codes seal-copy">{}</div>"#, cell(&sheet.seal.statement, "PGP".to_string()));
    let note = if cells.is_empty() { String::new() } else { format!("<p>{}</p>", escape(&labels.seal_more)) };
    let more = format!("{note}{copy}{more}");
    let key: String = form_urlencoded::byte_serialize(sheet.signer.as_bytes()).collect();
    format!(
        r#"<div class="seal-sheet"><h2>{}</h2><p>{}</p>{}<p class="seal-key">{}: {KEY_ADDRESS}{key}<br>{}: {}</p>{more}</div>"#,
        escape(&labels.seal_title),
        escape(&labels.seal_text),
        code_image(&sheet.seal.statement, SIGNED_CODE_MM, EcLevel::Q),
        escape(&labels.seal_key),
        escape(&labels.seal_fingerprint),
        escape(&sheet.fingerprint),
    )
}

#[cfg(test)]
mod tests;
