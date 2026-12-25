//! Text in the viewer, to read, select and copy.

use super::SHOWN;
use crate::PreviewWindow;
use slint::{ModelRc, SharedString, VecModel};

/// A field lays out all of its text at once, 100 bytes of memory to a letter: a file longer than this is shown as
/// several, one under another, and only those in sight are laid out.
const PIECE: usize = 128 * 1024;

/// Where a tab leads, in letters, as in a browser: the window's fields draw one as a single space.
const TAB: usize = 8;
/// Past this a text keeps its tabs as they are: one of nothing but tabs would grow eightfold.
const ALIGNED: usize = 1024 * 1024;

/// The text with spaces up to where each tab leads.
fn aligned(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut column = 0;
    for letter in text.chars() {
        let wide = if letter == '\t' { TAB - column % TAB } else { 1 };
        out.extend(std::iter::repeat_n(if letter == '\t' { ' ' } else { letter }, wide));
        column = if letter == '\n' { 0 } else { column + wide };
    }
    out
}

/// The text in pieces, each ending with a line where there is one to end with.
fn pieces(data: &[u8]) -> Vec<SharedString> {
    let mut whole = String::from_utf8_lossy(data).replace("\r\n", "\n");
    if whole.len() <= ALIGNED {
        whole = aligned(&whole);
    }
    // What some editors on Windows begin a file with is no part of its text.
    let mut rest = whole.trim_start_matches('\u{feff}');
    let mut pieces = Vec::new();
    while rest.len() > PIECE {
        let Some((head, _)) = rest.split_at_checked(rest.floor_char_boundary(PIECE)) else { break };
        // The line's own end is left out: the next piece begins a line anyway.
        let (end, next) = head.rfind('\n').map_or((head.len(), head.len()), |end| (end, end + 1));
        let (piece, left) = (rest.get(..end), rest.get(next..));
        let (Some(piece), Some(left)) = (piece, left) else { break };
        pieces.push(piece.into());
        rest = left;
    }
    pieces.push(rest.into());
    pieces
}

pub fn show(window: &PreviewWindow, data: &[u8]) {
    window.set_text(ModelRc::new(VecModel::from(pieces(data))));
    window.set_state(SHOWN);
}

#[cfg(test)]
mod tests;
