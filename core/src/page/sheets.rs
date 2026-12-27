//! Where a page is cut into sheets of paper: never through a line of text, and through a picture or a table's cell
//! only when it is taller than a sheet. Blitz lays a page out as one, and knows no sheets.

use super::{Page, Rows, whole};
use blitz_dom::{BaseDocument, Node, local_name};

/// Past this many sheets a page is not cut: a mail may ask for any height at all.
pub const MOST_SHEETS: usize = 500;

/// Rounding may let two neighbours overlap by this much.
const SLACK: u32 = 1;

/// Something that stays in one piece, in the screen's pixels from the page's top.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Piece {
    top: u32,
    bottom: u32,
    /// A line of text, and not a picture or a cell.
    line: bool,
}

/// What must not be cut through, in order.
struct Pieces {
    by_top: Vec<Piece>,
    /// Where the lines end.
    ends: Vec<u32>,
    /// Where the lines begin.
    starts: Vec<u32>,
}

impl Pieces {
    /// What is taller than a sheet is cut through anyway.
    fn new(mut pieces: Vec<Piece>, tallest: u32) -> Self {
        pieces.retain(|piece| piece.bottom > piece.top && piece.bottom - piece.top <= tallest);
        pieces.sort_unstable_by_key(|piece| piece.top);
        let lines = || pieces.iter().filter(|piece| piece.line);
        let mut ends: Vec<u32> = lines().map(|line| line.bottom).collect();
        ends.sort_unstable();
        Self { starts: lines().map(|line| line.top).collect(), ends, by_top: pieces }
    }

    /// The lowest place in a sheet, no lower than `end`, that runs through nothing `counts` takes.
    fn between(&self, top: u32, mut end: u32, counts: impl Fn(&Piece) -> bool) -> u32 {
        let above = self.by_top.partition_point(|piece| piece.top < end);
        // From the lowest up: a cut moved above one piece may run through another that begins higher.
        for piece in self.by_top.iter().take(above).rev().take_while(|piece| piece.top > top) {
            if counts(piece) && piece.top < end && piece.bottom > end.saturating_add(SLACK) {
                end = piece.top;
            }
        }
        end
    }

    /// Whether a cut runs through what the page begins with.
    fn opening_cut(&self, cut: u32) -> bool {
        let mut opening = self.by_top.iter().take_while(|piece| piece.top <= SLACK);
        opening.any(|piece| piece.bottom > cut.saturating_add(SLACK))
    }

    /// How many lines a cut runs through.
    fn lines_at(&self, cut: u32) -> usize {
        let begun = self.starts.partition_point(|start| *start < cut);
        begun.saturating_sub(self.ends.partition_point(|end| *end <= cut.saturating_add(SLACK)))
    }

    /// Where a sheet ends that begins at `top` and could reach to `end`.
    fn end_of(&self, top: u32, end: u32) -> u32 {
        let clean = self.between(top, end, |_| true);
        if clean - top >= (end - top) / 4 {
            return clean;
        }
        // Lines of columns side by side, at heights of their own, leave no place between all of them. Pictures and
        // cells still stay whole, and as few lines are cut as can be, in the sheet's lower half.
        let end = self.between(top, end, |piece| !piece.line);
        let half = top + (end - top) / 2;
        let from = self.starts.partition_point(|start| *start <= half);
        let to = self.starts.partition_point(|start| *start < end);
        let others = self.starts.get(from..to).unwrap_or_default().iter().rev().copied();
        std::iter::once(end).chain(others).min_by_key(|cut| self.lines_at(*cut)).unwrap_or(end)
    }
}

/// The sheets of a page `height` high, each at most `tallest`, and the first at most `first`: what is left of a sheet
/// begun already. That one is empty when what the page begins with fits only a whole one, or when the page has no place to
/// be cut there and fits whole on the next. `None` for more than `MOST_SHEETS`.
fn cut(height: u32, first: u32, tallest: u32, pieces: Vec<Piece>) -> Option<Vec<Rows>> {
    let pieces = Pieces::new(pieces, tallest);
    let mut sheets = Vec::new();
    let mut top = 0;
    while top < height {
        // Sheets with no height never end, and are refused here as well.
        if sheets.len() == MOST_SHEETS {
            return None;
        }
        let begun = sheets.is_empty() && first < tallest;
        let furthest = top.saturating_add(if begun { first } else { tallest });
        let end = if furthest >= height { height } else { pieces.end_of(top, furthest) };
        let torn = height <= tallest && end < height && pieces.lines_at(end) > 0;
        let end = if begun && (torn || pieces.opening_cut(end)) { top } else { end };
        sheets.push(Rows { top, count: end - top });
        top = end;
    }
    Some(sheets)
}

/// Whether a box stays whole by itself: a picture, or a table's cell, with which its row stays whole.
fn stays_whole(node: &Node) -> bool {
    node.element_data().is_some_and(|element| element.image_data().is_some())
        || [local_name!("td"), local_name!("th")].iter().any(|name| node.data.is_element_with_tag_name(name))
}

/// Every line, picture and cell of a page laid out at `scale` screen pixels to a CSS pixel. Walked without recursion.
fn pieces(document: &BaseDocument, scale: f64) -> Vec<Piece> {
    let mut pieces = Vec::new();
    let mut add = |top: f64, bottom: f64, line: bool| {
        pieces.push(Piece { top: whole(top.round(), u32::MAX), bottom: whole(bottom.round(), u32::MAX), line });
    };
    let mut stack = vec![(document.root_element().id, 0.0f64)];
    while let Some((id, above)) = stack.pop() {
        let Some(node) = document.get_node(id).filter(|node| node.is_element() || node.is_anonymous()) else {
            continue;
        };
        let layout = node.final_layout();
        let top = above + f64::from(layout.location.y);
        if stays_whole(node) {
            add(top * scale, (top + f64::from(layout.size.height)) * scale, false);
        }
        if let Some(text) = node.element_data().and_then(|element| element.inline_layout_data.as_deref()) {
            let inset = layout.padding.top + layout.border.top + text.content_box_subpixel_offset.y + text.block_offset;
            // Lines are measured in the screen's pixels already.
            let first = (top + f64::from(inset)) * scale;
            for line in text.layout.lines() {
                let place = line.metrics();
                add(first + f64::from(place.block_min_coord), first + f64::from(place.block_max_coord), true);
            }
        }
        let children = node.layout_children.borrow();
        stack.extend(children.as_ref().unwrap_or(&node.children).iter().map(|child| (*child, top)));
    }
    pieces
}

impl Page {
    /// The page in sheets, each `tallest` of the screen's pixels high at most, and the first `first`. `None` when they
    /// would be too many.
    #[must_use]
    pub fn sheets(&self, first: u32, tallest: u32) -> Option<Vec<Rows>> {
        cut(self.height(), first, tallest, pieces(&self.document, self.scale))
    }
}

#[cfg(test)]
mod tests;
