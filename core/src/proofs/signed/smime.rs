//! S/MIME mail (RFC 8551): `multipart/signed`, whose first part is signed by the second, and `application/pkcs7-mime`
//! with the signed part inside. The signed part is checked as its bytes stand in the mail, lines ending in CRLF, as
//! the signer saw it.

use super::{Failure, Report};
use crate::mime::{decode_encoded_words, decode_transfer, header_param, parse_headers, split_header_body};
use crate::safety::shown_line;

/// How far into a file to look for the headers of a mail.
const HEAD: usize = 16 * 1024;
const LONGEST_SENDER: usize = 120;

/// Whether `bytes` start as a mail does: header lines, one of them a `Content-Type`.
pub fn is_mail(bytes: &[u8]) -> bool {
    let head = bytes.get(..HEAD.min(bytes.len())).unwrap_or_default();
    let (headers, _) = split_header_body(head);
    if headers.first().is_none_or(|first| !first.is_ascii_alphabetic()) {
        return false;
    }
    parse_headers(headers).contains_key("content-type")
}

pub fn check(mail: &[u8]) -> Result<Report, Failure> {
    let mail = crlf(mail);
    let (head, body) = split_header_body(&mail);
    let headers = parse_headers(head);
    let sender = headers.get("from").map(|from| shown_line(&decode_encoded_words(from), LONGEST_SENDER));
    let kind = headers.get("content-type").ok_or(Failure::NotSignedMail)?;
    let media = kind.split(';').next().unwrap_or_default().trim().to_ascii_lowercase();
    let mut report = match media.as_str() {
        "multipart/signed" => {
            let protocol = header_param(kind, "protocol").unwrap_or_default().to_ascii_lowercase();
            if !matches!(protocol.as_str(), "application/pkcs7-signature" | "application/x-pkcs7-signature") {
                return Err(Failure::NotSignedMail);
            }
            let boundary = header_param(kind, "boundary").ok_or(Failure::Unreadable)?;
            let (signed, signature) = two_parts(body, &boundary).ok_or(Failure::Unreadable)?;
            let (signature_head, signature_body) = split_header_body(signature);
            let signature_headers = parse_headers(signature_head);
            let encoding = signature_headers.get("content-transfer-encoding").map(String::as_str);
            super::read(&decode_transfer(signature_body, encoding), Some(signed))?
        }
        "application/pkcs7-mime" | "application/x-pkcs7-mime" => {
            match header_param(kind, "smime-type").map(|kind| kind.to_ascii_lowercase()).as_deref() {
                None | Some("signed-data") => {}
                Some("enveloped-data" | "authenveloped-data") => return Err(Failure::Encrypted),
                Some(_) => return Err(Failure::NotSignedMail),
            }
            let encoding = headers.get("content-transfer-encoding").map(String::as_str);
            super::read(&decode_transfer(body, encoding), None)?
        }
        _ => return Err(Failure::NotSignedMail),
    };
    report.sender = sender.filter(|sender| !sender.is_empty());
    Ok(report)
}

/// Every line ending made CRLF, as mail is signed: a mail saved with bare LF is still the mail that was signed.
fn crlf(mail: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(mail.len() + mail.len() / 32);
    let mut previous = 0;
    for &byte in mail {
        if byte == b'\n' && previous != b'\r' {
            out.push(b'\r');
        }
        out.push(byte);
        previous = byte;
    }
    out
}

/// The first two parts of a multipart body, each without the CRLF that belongs to the delimiter after it.
fn two_parts<'a>(body: &'a [u8], boundary: &str) -> Option<(&'a [u8], &'a [u8])> {
    let delimiter = format!("--{boundary}");
    // Where each delimiter line starts, and where the line after it starts.
    let mut lines = Vec::with_capacity(3);
    let mut start = 0;
    // The body has CRLF line endings, so each piece but the last ends in a CR.
    for piece in body.split(|byte| *byte == b'\n') {
        let next = start + piece.len() + 1;
        let line = piece.strip_suffix(b"\r").unwrap_or(piece);
        if is_delimiter(line, delimiter.as_bytes()) {
            lines.push((start, next.min(body.len())));
            if lines.len() == 3 {
                break;
            }
        }
        start = next;
    }
    let [(_, first), (second_line, second), (third_line, _)] = lines.as_slice() else { return None };
    let first_part = body.get(*first..second_line.checked_sub(2)?)?;
    let second_part = body.get(*second..third_line.checked_sub(2)?)?;
    Some((first_part, second_part))
}

/// A delimiter line is the boundary, then `--` if it closes the body, then nothing but spaces (RFC 2046, 5.1.1).
fn is_delimiter(line: &[u8], delimiter: &[u8]) -> bool {
    let Some(rest) = line.strip_prefix(delimiter) else { return false };
    let rest = rest.strip_prefix(b"--").unwrap_or(rest);
    rest.iter().all(|byte| matches!(byte, b' ' | b'\t'))
}

#[cfg(test)]
mod tests;
