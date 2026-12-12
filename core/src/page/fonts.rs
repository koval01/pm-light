//! Room between the lines of Helvetica, Times and Courier on macOS.
//!
//! Apple's files of these three leave none, and WebKit has always added a seventh part of it for them by name, so that
//! they break lines where Arial, Times New Roman and Courier New do. Mail written on a Mac asks for Helvetica, and
//! `sans-serif` stands for it. Blitz reads the files as they are, and its lines stood too close: here the three are
//! read once, given the same room, and put before the system's own.

use blitz_dom::FontContext;
use parley::{GenericFamily, fontique::Blob};
use std::sync::Arc;

const ROOMIER: [(GenericFamily, &str); 3] =
    [(GenericFamily::SansSerif, "Helvetica"), (GenericFamily::Serif, "Times"), (GenericFamily::Monospace, "Courier")];

fn number<const N: usize>(file: &[u8], at: usize) -> Option<[u8; N]> {
    file.get(at..at.checked_add(N)?)?.try_into().ok()
}

fn offset(file: &[u8], at: usize) -> Option<usize> {
    usize::try_from(u32::from_be_bytes(number(file, at)?)).ok()
}

/// Where the `hhea` table of each font in the file begins, each place once: fonts of one file may share a table.
fn tables(file: &[u8]) -> Option<Vec<usize>> {
    let fonts = if file.starts_with(b"ttcf") {
        let count = offset(file, 8)?.min(64);
        (0..count).filter_map(|i| offset(file, 12 + 4 * i)).collect()
    } else {
        vec![0]
    };
    let mut found = Vec::new();
    for font in fonts {
        let count = usize::from(u16::from_be_bytes(number(file, font.checked_add(4)?)?));
        for i in 0..count {
            let record = font.checked_add(12 + 16 * i)?;
            if number(file, record) == Some(*b"hhea") {
                found.push(offset(file, record.checked_add(8)?)?);
            }
        }
    }
    found.sort_unstable();
    found.dedup();
    Some(found)
}

/// The font file with each ascent raised by 15 hundredths of the letters' height, as WebKit raises it. Nothing for a
/// file that cannot be read.
fn with_room(file: &[u8]) -> Option<Vec<u8>> {
    let mut roomy = file.to_vec();
    let tables = tables(file)?;
    for table in &tables {
        let ascent = i16::from_be_bytes(number(file, table.checked_add(4)?)?);
        let descent = i16::from_be_bytes(number(file, table.checked_add(6)?)?);
        let height = i32::from(ascent) - i32::from(descent);
        let raised = i16::try_from(i32::from(ascent) + (height * 15 + 50) / 100).ok()?;
        roomy.get_mut(table + 4..table + 6)?.copy_from_slice(&raised.to_be_bytes());
    }
    (!tables.is_empty()).then_some(roomy)
}

pub fn give_room(context: &mut FontContext) {
    for (generic, name) in ROOMIER {
        let file = context.collection.family_by_name(name).and_then(|family| family.fonts().first()?.load(None));
        let Some(roomy) = file.and_then(|file| with_room(file.as_ref())) else { continue };
        context.collection.register_fonts(Blob::new(Arc::new(roomy)), None);
        if let Some(family) = context.collection.family_id(name) {
            context.collection.set_generic_families(generic, std::iter::once(family));
        }
    }
}

#[cfg(test)]
mod tests;
