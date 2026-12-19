//! Reads a decrypted PGP/MIME body: the first text and HTML parts, every file, and the subject in its headers.
//!
//! Headers, their parameters and the encodings are read by `mailparse`. The walk over the parts is here, because that
//! crate gives up the whole mail for one part it cannot read, and takes a line that only starts as a boundary for one.

use crate::pattern::{Pattern, group};
use encoding_rs::Encoding;
use mailparse::{DispositionType, MailHeaderMap, ParsedContentType, body::Body, parse_content_disposition};
use regex::bytes::Regex;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MimeAttachment {
    pub name: String,
    pub mime: String,
    pub content_id: Option<String>,
    pub inline: bool,
    #[serde(with = "as_text")]
    pub data: Vec<u8>,
}

/// Files go to the disk as JSON, where a list of numbers would take four times the room.
mod as_text {
    use base64::{Engine, engine::general_purpose::STANDARD};
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    pub fn serialize<S: Serializer>(data: &[u8], out: S) -> Result<S::Ok, S::Error> {
        out.serialize_str(&STANDARD.encode(data))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(input: D) -> Result<Vec<u8>, D::Error> {
        STANDARD.decode(String::deserialize(input)?).map_err(D::Error::custom)
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct MimeResult {
    pub text: Option<String>,
    pub html: Option<String>,
    pub attachments: Vec<MimeAttachment>,
    /// The signature of a mail that is `multipart/signed` as a whole, RFC 3156, kept out of its files.
    pub signed: Option<SignedPart>,
    /// The subject in the headers of the encrypted part itself, where a sender hides it from the server.
    pub subject: Option<String>,
}

/// The part a detached OpenPGP signature covers, its lines ended by CRLF as it was signed, and the signature.
#[derive(Debug, PartialEq, Eq)]
pub struct SignedPart {
    pub data: Vec<u8>,
    pub signature: Vec<u8>,
}

const MAX_DEPTH: usize = 32;
const MAX_PARTS: usize = 2000;
/// An armored signature is well under a kilobyte; one larger than this is not read as one.
const MAX_SIGNATURE: usize = 64 * 1024;
/// A subject longer than a mail's whole line, RFC 5322's 998 characters, is no one's subject.
const MAX_SUBJECT: usize = 998;

/// Within a word or a quoted name too, where the standard has no encoded words and senders write them anyway.
pub(crate) static ENCODED_WORD: Pattern = Pattern::new(r"=\?[^?\s]+\?[bBqQ]\?[^?\r\n]*\?=");

/// The body as it was before it was made fit for mail. One that cannot be decoded is empty: half of a file is not the
/// file.
pub(crate) fn decode_body(body: &[u8], encoding: Option<&str>) -> Vec<u8> {
    let encoding = encoding.map(|encoding| encoding.trim().to_ascii_lowercase());
    let written_out =
        if encoding.as_deref() == Some("quoted-printable") { write_out(body) } else { Cow::Borrowed(body) };
    match Body::new(&written_out, &ParsedContentType::default(), &encoding) {
        Body::Base64(encoded) | Body::QuotedPrintable(encoded) => encoded.get_decoded().unwrap_or_default(),
        Body::SevenBit(_) | Body::EightBit(_) | Body::Binary(_) => body.to_vec(),
    }
}

/// Quoted-printable with every byte that has no place in it written out, and every equals sign that encodes nothing.
/// Senders leave both in as they are, and the decoder would drop them: every "é" of a mail, with no word of it.
fn write_out(body: &[u8]) -> Cow<'_, [u8]> {
    let mut out: Option<Vec<u8>> = None;
    for (at, &byte) in body.iter().enumerate() {
        let stays = match byte {
            b'=' => encodes(body.get(at + 1..).unwrap_or_default()),
            _ => matches!(byte, b'\t' | b'\r' | b'\n' | b' '..=b'~'),
        };
        if stays {
            if let Some(out) = &mut out {
                out.push(byte);
            }
        } else {
            let out = out.get_or_insert_with(|| body.get(..at).unwrap_or_default().to_vec());
            out.push(b'=');
            out.extend_from_slice(crate::hex(&[byte]).to_ascii_uppercase().as_bytes());
        }
    }
    out.map_or(Cow::Borrowed(body), Cow::Owned)
}

/// Whether an equals sign before `rest` means something: a byte in two digits, or a line that goes on.
fn encodes(rest: &[u8]) -> bool {
    match rest {
        [high, low, ..] if high.is_ascii_hexdigit() && low.is_ascii_hexdigit() => true,
        _ => {
            let blank = rest.iter().take_while(|byte| matches!(byte, b' ' | b'\t')).count();
            matches!(rest.get(blank..), Some([] | [b'\n', ..] | [b'\r', b'\n', ..]))
        }
    }
}

fn decode_charset(bytes: &[u8], charset: Option<&str>) -> String {
    let encoding = charset.and_then(|c| Encoding::for_label(c.as_bytes())).unwrap_or(encoding_rs::UTF_8);
    encoding.decode(bytes).0.into_owned()
}

/// RFC 2047: =?charset?B?...?= and =?charset?Q?...?= in file names.
pub fn decode_encoded_words(value: &str) -> String {
    ENCODED_WORD
        .replace_all(value, |captures: &regex::Captures<'_>| {
            let line = format!("X: {}", group(captures, 0));
            mailparse::parse_header(line.as_bytes()).map_or_else(|_| String::new(), |(header, _)| header.get_value())
        })
        .into_owned()
}

fn split_parts<'a>(body: &'a [u8], boundary: &str) -> Vec<&'a [u8]> {
    let pattern = format!(r"(?:\A|\r?\n)--{}(--)?[ \t]*(?:\r?\n|\z)", regex::escape(boundary));
    let Ok(delimiter) = Regex::new(&pattern) else {
        return Vec::new();
    };
    let mut parts = Vec::new();
    let mut start = None;
    for captures in delimiter.captures_iter(body) {
        let Some(whole) = captures.get(0) else { continue };
        if let Some(from) = start {
            parts.extend(body.get(from..whole.start()));
        }
        if captures.get(1).is_some() {
            return parts;
        }
        start = Some(whole.end());
    }
    if let Some(from) = start {
        parts.extend(body.get(from..)); // unterminated multipart
    }
    parts
}

fn collect_leaves(raw: &[u8], out: &mut MimeResult, depth: usize) {
    // A part whose headers make no sense is shown as it came, and the rest of the mail is read all the same.
    let (headers, start) = mailparse::parse_headers(raw).unwrap_or_default();
    let body = raw.get(start..).unwrap_or_default();
    let content_type = headers
        .get_first_value("content-type")
        .map_or_else(ParsedContentType::default, |value| mailparse::parse_content_type(&value));
    let kind = content_type.mimetype.as_str();

    if kind.starts_with("multipart/") {
        if let Some(boundary) = content_type.params.get("boundary") {
            // Nesting has no legitimate use this deep, and recursion must not run out of stack.
            if depth < MAX_DEPTH {
                for part in split_parts(body, boundary).into_iter().take(MAX_PARTS) {
                    collect_leaves(part, out, depth + 1);
                }
            }
        }
        return;
    }

    let disposition = headers
        .get_first_value("content-disposition")
        .filter(|value| !value.trim().is_empty())
        .map(|value| parse_content_disposition(&value));
    let name = disposition
        .as_ref()
        .and_then(|disposition| disposition.params.get("filename"))
        .or_else(|| content_type.params.get("name"))
        .map(|name| decode_encoded_words(name));
    let content_id = headers
        .get_first_value("content-id")
        .map(|id| id.trim().trim_start_matches('<').trim_end_matches('>').to_string());
    let data = decode_body(body, headers.get_first_value("content-transfer-encoding").as_deref());
    let placed = disposition.map(|disposition| disposition.disposition);
    let is_file = placed == Some(DispositionType::Attachment) || name.is_some() || content_id.is_some();
    let charset = content_type.params.get("charset").map(String::as_str);

    if !is_file && kind == "text/html" {
        out.html.get_or_insert_with(|| decode_charset(&data, charset));
    } else if !is_file && kind == "text/plain" {
        out.text.get_or_insert_with(|| decode_charset(&data, charset));
    } else if is_file || !kind.starts_with("text/") {
        out.attachments.push(MimeAttachment {
            name: name.unwrap_or_else(|| "attachment".to_string()),
            mime: kind.to_string(),
            inline: placed.map_or_else(|| content_id.is_some(), |placed| placed == DispositionType::Inline),
            content_id,
            data,
        });
    }
}

#[must_use]
pub fn parse_mime(raw: &[u8]) -> MimeResult {
    let mut out = MimeResult { subject: subject_of(raw), ..MimeResult::default() };
    match signed_parts(raw) {
        Some((content, signed)) => {
            collect_leaves(content, &mut out, 1);
            out.signed = Some(signed);
        }
        None => collect_leaves(raw, &mut out, 0),
    }
    out
}

/// The subject of the outermost part, as Proton's `processMIME` takes it.
fn subject_of(raw: &[u8]) -> Option<String> {
    let (headers, _) = mailparse::parse_headers(raw).ok()?;
    let subject = headers.get_first_value("subject")?;
    let subject = subject.trim();
    (!subject.is_empty() && subject.chars().count() <= MAX_SUBJECT).then(|| subject.to_string())
}

/// A mail signed as a whole: its content and the signature, when it is `multipart/signed` for OpenPGP with exactly
/// those two parts. Anything else is read as any other mail, its signature a file.
fn signed_parts(raw: &[u8]) -> Option<(&[u8], SignedPart)> {
    let (headers, start) = mailparse::parse_headers(raw).ok()?;
    let content_type = mailparse::parse_content_type(&headers.get_first_value("content-type")?);
    let protocol = content_type.params.get("protocol")?;
    if content_type.mimetype != "multipart/signed" || !protocol.eq_ignore_ascii_case("application/pgp-signature") {
        return None;
    }
    let boundary = content_type.params.get("boundary")?;
    let [content, signature] = split_parts(raw.get(start..)?, boundary)[..] else { return None };
    let (signature_headers, body_start) = mailparse::parse_headers(signature).ok()?;
    let kind = mailparse::parse_content_type(&signature_headers.get_first_value("content-type")?).mimetype;
    let body = signature.get(body_start..)?;
    if kind != "application/pgp-signature" || body.len() > MAX_SIGNATURE {
        return None;
    }
    let encoding = signature_headers.get_first_value("content-transfer-encoding");
    let signature = decode_body(body, encoding.as_deref());
    Some((content, SignedPart { data: with_crlf(content), signature }))
}

/// Lines ended by CRLF, as RFC 3156 has the part signed whatever the way it came by did to them.
fn with_crlf(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() + data.len() / 32);
    let mut previous = 0;
    for &byte in data {
        if byte == b'\n' && previous != b'\r' {
            out.push(b'\r');
        }
        out.push(byte);
        previous = byte;
    }
    out
}

#[cfg(test)]
mod tests;
