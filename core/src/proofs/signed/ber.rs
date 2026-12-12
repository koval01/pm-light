//! BER, as many mail programs write a signature, rewritten as the DER the parser reads. Lengths left open are closed,
//! long forms are made short, and an OCTET STRING sent in pieces is joined. A value already in DER comes out as it
//! went in, so the bytes a signature covers do not change.
//!
//! The input is hostile: depth is bounded, every length is checked against what is left, and nothing is copied that
//! was not read.

/// Deeper than any signature: a file nested further is an attack on the stack, not a signature.
const MAX_DEPTH: usize = 48;
const OCTET_STRING: u8 = 0x04;
const CONSTRUCTED: u8 = 0x20;
/// An OCTET STRING sent in pieces: its tag with the constructed bit set.
const OCTET_STRING_IN_PIECES: u8 = 0x24;

/// Why the bytes are not BER the app can read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Broken {
    /// Ends in the middle of a value.
    Short,
    /// A length that cannot be, or an open length on a value that cannot have one.
    Length,
    /// Nested past `MAX_DEPTH`.
    Deep,
    /// Bytes after the one value the file holds.
    Trailing,
}

/// The one value in `input`, as DER.
///
/// # Errors
/// When `input` is not a single well-formed BER value.
pub fn to_der(input: &[u8]) -> Result<Vec<u8>, Broken> {
    let mut out = Vec::with_capacity(input.len());
    let used = value(input, 0, &mut out)?;
    if used == input.len() { Ok(out) } else { Err(Broken::Trailing) }
}

/// The one value at the start of `input`, as DER, when all that follows it is zero bytes: a PDF keeps room for its
/// signature and fills what the signature leaves with zeros.
///
/// # Errors
/// When `input` does not start with a well-formed BER value, or anything but zeros follows it.
pub fn to_der_padded(input: &[u8]) -> Result<Vec<u8>, Broken> {
    let mut out = Vec::with_capacity(input.len());
    let used = value(input, 0, &mut out)?;
    let rest = input.get(used..).ok_or(Broken::Short)?;
    if rest.iter().all(|byte| *byte == 0) { Ok(out) } else { Err(Broken::Trailing) }
}

/// Reads one value at the start of `input` and writes it to `out`; returns how many bytes it took.
fn value(input: &[u8], depth: usize, out: &mut Vec<u8>) -> Result<usize, Broken> {
    if depth > MAX_DEPTH {
        return Err(Broken::Deep);
    }
    let (tag, after_tag) = tag(input)?;
    let first = *tag.first().ok_or(Broken::Short)?;
    let constructed = first & CONSTRUCTED != 0;
    let rest = input.get(after_tag..).ok_or(Broken::Short)?;
    let (length, after_length) = length(rest)?;
    let body = rest.get(after_length..).ok_or(Broken::Short)?;
    let header = after_tag + after_length;

    if !constructed {
        let length = length.ok_or(Broken::Length)?;
        let content = body.get(..length).ok_or(Broken::Short)?;
        write(out, tag, content);
        return Ok(header + length);
    }

    // The children, read from a value of known length or up to the two zero bytes that close an open one.
    let mut children = Vec::new();
    let mut joined = Vec::new();
    let mut at = 0;
    let joins = first == OCTET_STRING_IN_PIECES;
    loop {
        let left = if let Some(length) = length {
            let inside = body.get(..length).ok_or(Broken::Short)?;
            if at == length {
                break;
            }
            inside.get(at..).ok_or(Broken::Short)?
        } else {
            let left = body.get(at..).ok_or(Broken::Short)?;
            if left.starts_with(&[0, 0]) {
                at += 2;
                break;
            }
            left
        };
        let mut child = Vec::new();
        let before = at;
        at += value(left, depth + 1, &mut child)?;
        // A value takes at least its tag and its length: one that took nothing would be read again forever.
        if at == before {
            return Err(Broken::Length);
        }
        if joins {
            // In DER an OCTET STRING is never in pieces, and each piece must be one itself.
            joined.extend_from_slice(primitive_content(&child, OCTET_STRING).ok_or(Broken::Length)?);
        } else {
            children.extend_from_slice(&child);
        }
    }
    if joins {
        write(out, &[OCTET_STRING], &joined);
    } else {
        write(out, tag, &children);
    }
    Ok(header + at)
}

/// The tag's bytes, and where the length starts.
fn tag(input: &[u8]) -> Result<(&[u8], usize), Broken> {
    let first = *input.first().ok_or(Broken::Short)?;
    if first & 0x1f != 0x1f {
        return Ok((input.get(..1).ok_or(Broken::Short)?, 1));
    }
    // A high tag number goes on while the top bit is set. Five bytes is more than any real number.
    for at in 1..=5 {
        if input.get(at).ok_or(Broken::Short)? & 0x80 == 0 {
            return Ok((input.get(..=at).ok_or(Broken::Short)?, at + 1));
        }
    }
    Err(Broken::Length)
}

/// The length, `None` when it is left open, and where the content starts.
fn length(input: &[u8]) -> Result<(Option<usize>, usize), Broken> {
    let first = *input.first().ok_or(Broken::Short)?;
    if first < 0x80 {
        return Ok((Some(usize::from(first)), 1));
    }
    if first == 0x80 {
        return Ok((None, 1));
    }
    let count = usize::from(first & 0x7f);
    // Four bytes say up to 4 GiB, far past anything the app takes in.
    if count > 4 {
        return Err(Broken::Length);
    }
    let bytes = input.get(1..=count).ok_or(Broken::Short)?;
    let length = bytes.iter().fold(0usize, |length, byte| (length << 8) + usize::from(*byte));
    Ok((Some(length), 1 + count))
}

fn write(out: &mut Vec<u8>, tag: &[u8], content: &[u8]) {
    out.extend_from_slice(tag);
    let length = content.len();
    if length < 0x80 {
        out.push(u8::try_from(length).unwrap_or_default());
    } else {
        let bytes = length.to_be_bytes();
        let skip = bytes.iter().take_while(|byte| **byte == 0).count();
        let used = bytes.get(skip..).unwrap_or_default();
        // At most eight bytes of length, so the count never reaches the bit that marks the long form.
        out.push(0x80 + u8::try_from(used.len()).unwrap_or_default());
        out.extend_from_slice(used);
    }
    out.extend_from_slice(content);
}

/// The content of a DER value just written, if it is a primitive with the tag given.
fn primitive_content(der: &[u8], tag: u8) -> Option<&[u8]> {
    if *der.first()? != tag {
        return None;
    }
    let (length, at) = length(der.get(1..)?).ok()?;
    der.get(1 + at..1 + at + length?)
}

#[cfg(test)]
mod tests;
