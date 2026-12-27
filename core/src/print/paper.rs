//! A document on sheets of paper, as a PDF of the paper's own size.
//!
//! It is laid out by Blitz, cut into sheets and written by krilla, with no web engine. The heading and the mail are pages of their own, since a mail's styles could otherwise
//! change who it says it is from. Run it on a thread with `STACK` of stack.

use super::{BOTTOM_MARGIN_MM, MM_ON_PAPER, PrintDocument, PrintOptions, TOP_MARGIN_MM};
use crate::{
    html::hints::hints,
    page::{
        Fonts, Page, READER_STYLE, Rows, Sight,
        pdf::{POINTS_TO_A_PIXEL, Pdf, Place, Sheet},
        sheets::MOST_SHEETS,
        whole,
    },
};

/// Points of the layout to a CSS pixel: how finely letters and lines find their places.
const SCALE: f64 = 3.0;
const POINTS_TO_A_MM: f64 = 72.0 / 25.4;
/// As wide as `.print-part` keeps them, with room for the marks on the left.
const LEFT_MARGIN_MM: f64 = 22.0;
const RIGHT_MARGIN_MM: f64 = 18.0;
/// Between two mails on one sheet.
const GAP_MM: f64 = 8.0;
/// With less of the sheet left than this, what does not end there begins on the next.
const LEAST_ROOM_MM: f64 = 20.0;
/// From smaller than A7 to larger than A0, in points: a printer that names anything else is not believed.
const SIDES: std::ops::RangeInclusive<f64> = 200.0..=5_000.0;
const BODY: &str = "body{margin:0;color:#000;font:14px system-ui,sans-serif;overflow-wrap:break-word}";

/// The paper as it is printed on, turned already, in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paper {
    pub width: f64,
    pub height: f64,
}

fn dots(mm: f64) -> u32 {
    whole((mm * POINTS_TO_A_MM / POINTS_TO_A_PIXEL * SCALE).floor(), u32::MAX)
}

impl Paper {
    /// Where the text goes: the paper without its margins. Nothing for paper no printer has.
    fn text(self) -> Option<Sight> {
        if !SIDES.contains(&self.width) || !SIDES.contains(&self.height) {
            return None;
        }
        let (width, height) = (self.width / POINTS_TO_A_MM, self.height / POINTS_TO_A_MM);
        Some(Sight {
            width: dots(width - LEFT_MARGIN_MM - RIGHT_MARGIN_MM),
            height: dots(height - TOP_MARGIN_MM - BOTTOM_MARGIN_MM),
            scale: SCALE,
        })
    }

    /// The marks at the edge, on a page as large as the paper. Their places are given for WebKit, which prints a page
    /// smaller than CSS says; here nothing does, so they are drawn as much larger.
    fn marks(self, document: &PrintDocument, marks: &str, fonts: &Fonts) -> Option<Page> {
        let html = format!(
            r#"<!doctype html><html><head><meta charset="utf-8"><style>{}{BODY}</style></head><body><div style="position:absolute;left:0;top:{TOP_MARGIN_MM}mm;width:50%;transform-origin:0 0;transform:scale({MM_ON_PAPER})">{marks}</div></body></html>"#,
            document.style
        );
        let side = |points: f64| dots(points / POINTS_TO_A_MM);
        open(&html, fonts, Sight { width: side(self.width), height: side(self.height), scale: SCALE })
    }
}

/// Where a block goes under the `used` rows of a sheet.
fn place(used: u32) -> Place {
    Place {
        left: LEFT_MARGIN_MM * POINTS_TO_A_MM,
        top: TOP_MARGIN_MM.mul_add(POINTS_TO_A_MM, f64::from(used) * POINTS_TO_A_PIXEL / SCALE),
    }
}

/// The rows used once a gap is left for the next heading. Nothing when it would stand at the sheet's foot by itself.
fn after_gap(used: u32, tallest: u32) -> Option<u32> {
    let used = used + dots(GAP_MM);
    (used + dots(LEAST_ROOM_MM) <= tallest).then_some(used)
}

/// The rows a page `height` high may take of a sheet: none of the last few, unless it ends in them.
fn room(used: u32, height: u32, tallest: u32) -> u32 {
    let room = tallest - used;
    if room < dots(LEAST_ROOM_MM) && height > room { 0 } else { room }
}

fn open(html: &str, fonts: &Fonts, sight: Sight) -> Option<Page> {
    Page::open(html, fonts, sight).inspect_err(|refused| log::info!("a printout refused by Blitz: {refused:?}")).ok()
}

/// Where a block begins.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Start {
    Sheet,
    Gap,
    Here,
}

/// A heading or a mail.
struct Block<'a> {
    html: &'a str,
    marks: &'a str,
    start: Start,
}

fn blocks<'a>(document: &'a PrintDocument, options: &PrintOptions) -> Vec<Block<'a>> {
    let mut blocks = Vec::new();
    for (index, part) in document.parts.iter().enumerate() {
        let start = if index == 0 || options.new_sheet_each { Start::Sheet } else { Start::Gap };
        blocks.push(Block { html: &part.head, marks: &part.marks, start });
        blocks.push(Block { html: &part.html, marks: "", start: Start::Here });
    }
    blocks
}

struct Flow<'a> {
    document: &'a PrintDocument,
    paper: Paper,
    text: Sight,
    fonts: &'a Fonts,
    blocks: std::vec::IntoIter<Block<'a>>,
    /// The block being printed, and what of it is still to come.
    laid: Option<(Page, std::vec::IntoIter<Rows>)>,
}

impl Flow<'_> {
    fn ended(&self) -> bool {
        self.laid.is_none() && self.blocks.as_slice().is_empty()
    }

    fn open(&self, html: &str) -> Option<Page> {
        let hinted = hints(html);
        let html = format!(
            r#"<!doctype html><html><head><meta charset="utf-8"><style>{READER_STYLE}{BODY}{}{}</style></head><body>{}</body></html>"#,
            hinted.style, self.document.fit, hinted.html
        );
        open(&html, self.fonts, self.text)
    }

    /// Fills one sheet. Nothing when a page is refused: a printout with a part missing would look whole.
    fn fill(&mut self, sheet: &mut Sheet<'_, '_>) -> Option<()> {
        let (tallest, mut used) = (self.text.height, 0);
        loop {
            if let Some((page, rest)) = &mut self.laid {
                if let Some(rows) = rest.next() {
                    sheet.put(page, rows, place(used));
                    used += rows.count;
                }
                if !rest.as_slice().is_empty() {
                    return Some(());
                }
                self.laid = None;
            }
            let Some(start) = self.blocks.as_slice().first().map(|block| block.start) else { return Some(()) };
            if used > 0 && start != Start::Here {
                let next = if start == Start::Sheet { None } else { after_gap(used, tallest) };
                let Some(next) = next else { return Some(()) };
                used = next;
            }
            let block = self.blocks.next()?;
            if !block.marks.is_empty() {
                let mut marks = self.paper.marks(self.document, block.marks, self.fonts)?;
                let rows = Rows { top: 0, count: marks.sight().height };
                sheet.put(&mut marks, rows, Place { left: 0.0, top: 0.0 });
            }
            let page = self.open(block.html)?;
            let rows = page.sheets(room(used, page.height(), tallest), tallest)?;
            self.laid = Some((page, rows.into_iter()));
        }
    }
}

/// The file to print. Nothing when Blitz refuses a mail in it, something in one cannot be shown, it takes too many
/// sheets, or there is no such paper.
#[must_use]
pub fn on_paper(document: &PrintDocument, options: &PrintOptions, paper: Paper, fonts: &Fonts) -> Option<Vec<u8>> {
    let blocks = blocks(document, options).into_iter();
    let mut flow = Flow { document, paper, text: paper.text()?, fonts, blocks, laid: None };
    let mut pdf = Pdf::new(options.grayscale);
    for _ in 0..MOST_SHEETS {
        let mut filled = None;
        if !pdf.sheet((paper.width, paper.height), |sheet| filled = flow.fill(sheet)) {
            return None;
        }
        filled?;
        if flow.ended() {
            return pdf.finish();
        }
    }
    None
}

#[cfg(test)]
mod tests;
