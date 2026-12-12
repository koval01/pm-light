//! Signatures inside a PDF (ISO 32000-1, 12.8; `PAdES`, ETSI EN 319 142-1). Each one names the bytes it signs by a
//! `/ByteRange` of two pieces, the whole file but the hole its own `/Contents` fills, and holds a detached CMS
//! signature of those bytes in that hole as hexadecimal.
//!
//! The file is not parsed as a PDF: a signature's place is found by its `/ByteRange` alone, and the hole it leaves
//! must be exactly one hexadecimal string. What a signature does not cover is said, not hidden: a file added to
//! after a signature shows the signer's revision plus whatever came later, and the page says so.
//!
//! The input is hostile: the count of signatures is bounded, every number is checked against the file, and a range
//! that leaves out more than its own signature is refused rather than read.

use super::{Failure, InPdf, Report, Signer, Unsupported, Verdict, ber, read};

/// More signatures than this in one file is not a document people signed.
const MOST_SIGNATURES: usize = 8;
const BYTE_RANGE: &[u8] = b"/ByteRange";
/// Twelve digits say up to a terabyte, far past anything the app takes in.
const LONGEST_NUMBER: usize = 12;
/// Where the header of a PDF may start: readers look this far for it.
const HEADER_WITHIN: usize = 1024;

/// Whether `bytes` are a PDF, by the header readers look for.
pub fn is_pdf(bytes: &[u8]) -> bool {
    let head = bytes.get(..HEADER_WITHIN.min(bytes.len())).unwrap_or_default();
    head.windows(5).any(|window| window == b"%PDF-")
}

/// Whether `bytes` are a PDF that names at least one signature.
pub fn is_signed(bytes: &[u8]) -> bool {
    is_pdf(bytes) && starts(bytes).next().is_some()
}

/// Every place `/ByteRange` starts.
fn starts(bytes: &[u8]) -> impl Iterator<Item = usize> + '_ {
    bytes
        .iter()
        .enumerate()
        .filter(|(_, byte)| **byte == b'/')
        .map(|(at, _)| at)
        .filter(|at| bytes.get(*at..).is_some_and(|rest| rest.starts_with(BYTE_RANGE)))
}

/// The two pieces a signature covers: from the start of the file up to its hole, and from after the hole on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Range {
    pub hole_start: usize,
    pub hole_end: usize,
    pub end: usize,
}

/// Checks every signature in a PDF, in the order they stand in the file.
///
/// # Errors
/// `NotSigned` when the file names no signature, `TooManySigners` past the limit. A signature that cannot be read is
/// a signer of its own, so that the page shows it.
pub fn check(bytes: &[u8]) -> Result<Report, Failure> {
    let mut found: Vec<Option<Range>> = Vec::new();
    for at in starts(bytes) {
        let range =
            bytes.get(at + BYTE_RANGE.len()..).and_then(numbers).and_then(|numbers| range(numbers, bytes.len()));
        // The same range written twice is one signature.
        if range.is_none() || !found.contains(&range) {
            found.push(range);
        }
        if found.len() > MOST_SIGNATURES {
            return Err(Failure::TooManySigners);
        }
    }
    if found.is_empty() {
        return Err(Failure::NotSigned);
    }
    let of = found.len();
    let mut signers = Vec::new();
    for (index, range) in found.into_iter().enumerate() {
        let added_after = range
            .is_some_and(|range| bytes.get(range.end..).is_some_and(|rest| !rest.iter().all(u8::is_ascii_whitespace)));
        let place = InPdf { number: index + 1, of, added_after };
        match range.and_then(|range| signature(bytes, range)) {
            Some(report) => {
                let not_of_file = report.attached.is_some();
                signers.extend(report.signers.into_iter().map(|mut signer| {
                    // A signature that holds content of its own signs that, not the file: an old SHA-1 form, or a
                    // time stamp, which signs a digest of the file this module does not compare yet.
                    if not_of_file {
                        signer.verdict = Verdict::Unsupported(Unsupported::NotOfFile);
                    }
                    signer.in_pdf = Some(place);
                    signer
                }));
            }
            None => signers.push(Signer {
                verdict: Verdict::Unsupported(Unsupported::Unreadable),
                holder: None,
                signed_at: None,
                hash: None,
                in_pdf: Some(place),
            }),
        }
    }
    Ok(Report { signers, attached: None, content_length: bytes.len(), sender: None })
}

/// The four numbers in `[a b c d]` at the start of `text`, after any whitespace.
fn numbers(text: &[u8]) -> Option<[usize; 4]> {
    let mut rest = skip_space(text).strip_prefix(b"[")?;
    let mut numbers = [0; 4];
    for slot in &mut numbers {
        rest = skip_space(rest);
        let digits = rest.iter().take_while(|byte| byte.is_ascii_digit()).count();
        if digits == 0 || digits > LONGEST_NUMBER {
            return None;
        }
        let (number, after) = rest.split_at_checked(digits)?;
        *slot = std::str::from_utf8(number).ok()?.parse().ok()?;
        rest = after;
    }
    skip_space(rest).starts_with(b"]").then_some(numbers)
}

fn skip_space(text: &[u8]) -> &[u8] {
    let spaces = text.iter().take_while(|byte| byte.is_ascii_whitespace()).count();
    text.get(spaces..).unwrap_or_default()
}

/// A range as the standard has it: from the start of the file, a hole, then a second piece inside the file. A hole
/// that is empty or turned around is no hexadecimal string, and is refused where the signature is read.
fn range([start, first, hole_end, second]: [usize; 4], length: usize) -> Option<Range> {
    let end = hole_end.checked_add(second)?;
    (start == 0 && end <= length).then_some(Range { hole_start: first, hole_end, end })
}

/// The signature in the hole of `range`, checked against the bytes around it.
fn signature(bytes: &[u8], range: Range) -> Option<Report> {
    let hole = bytes.get(range.hole_start..range.hole_end)?;
    let cms = ber::to_der_padded(&hex(hole)?).ok()?;
    let covered = [bytes.get(..range.hole_start)?, bytes.get(range.hole_end..range.end)?].concat();
    read(&cms, Some(&covered)).ok()
}

/// The bytes of a hexadecimal string `<...>` that fills the hole whole; whitespace inside it is allowed.
fn hex(hole: &[u8]) -> Option<Vec<u8>> {
    let inside = hole.strip_prefix(b"<")?.strip_suffix(b">")?;
    let digits: Vec<u8> = inside.iter().copied().filter(|byte| !byte.is_ascii_whitespace()).collect();
    if digits.is_empty() {
        return None;
    }
    let mut out = Vec::with_capacity(digits.len().div_ceil(2));
    for pair in digits.chunks(2) {
        let high = nibble(*pair.first()?)?;
        // An odd last digit is followed by a zero (ISO 32000-1, 7.3.4.3).
        let low = pair.get(1).map_or(Some(0), |digit| nibble(*digit))?;
        out.push((high << 4) + low);
    }
    Some(out)
}

fn nibble(digit: u8) -> Option<u8> {
    char::from(digit).to_digit(16).and_then(|value| u8::try_from(value).ok())
}

#[cfg(test)]
mod tests;
