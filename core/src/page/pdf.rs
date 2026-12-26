//! A page put on paper: what Blitz would paint into pixels goes into a PDF as letters, lines and pictures, by krilla.
//!
//! It makes no connection and reads no file: letters come from the fonts the page was laid out with, pictures as the
//! points Blitz made of them. What paper has no way to show is left out: blurred shadows and masks.

mod fonts;
mod painter;
mod paints;

use super::{Page, Rows, narrow};
use fonts::{Faces, Words};
use krilla::{
    Document,
    geom::{PathBuilder, Rect, Transform},
    page::PageSettings,
    paint::FillRule,
};
use painter::Painter;

/// PDF counts in points, 72 to an inch; CSS in pixels, 96 to an inch.
pub const POINTS_TO_A_PIXEL: f64 = 0.75;

/// Where a piece of a page goes on a sheet, in points from the sheet's top left corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub left: f64,
    pub top: f64,
}

/// A PDF being written, sheet by sheet.
#[derive(Default)]
pub struct Pdf {
    document: Document,
    faces: Faces,
}

impl Pdf {
    /// A sheet of `width` by `height` points with `rows` of `page` at `place`. False when the sheet has no size.
    pub fn sheet(&mut self, (width, height): (f64, f64), page: &mut Page, rows: Rows, place: Place) -> bool {
        let Some(settings) = PageSettings::from_wh(narrow(width), narrow(height)) else { return false };
        let words = Words::of(&page.document);
        let mut sheet = self.document.start_page_with(settings);
        let mut surface = sheet.surface();
        let scale = POINTS_TO_A_PIXEL / page.sight.scale;
        let mut window = PathBuilder::new();
        let size = (f64::from(page.sight.width) * scale, f64::from(rows.count) * scale);
        if let Some(area) = Rect::from_xywh(narrow(place.left), narrow(place.top), narrow(size.0), narrow(size.1)) {
            window.push_rect(area);
        }
        let Some(window) = window.finish() else { return false };
        surface.push_clip_path(&window, &FillRule::NonZero);
        surface.push_transform(&Transform::from_row(
            narrow(scale),
            0.0,
            0.0,
            narrow(scale),
            narrow(place.left),
            narrow(place.top),
        ));
        let mut painter = Painter::new(&mut surface, &mut self.faces, &words);
        page.paint_into(&mut painter, rows);
        painter.end();
        surface.pop();
        surface.pop();
        true
    }

    /// The file. Nothing when krilla could not write it.
    #[must_use]
    pub fn finish(self) -> Option<Vec<u8>> {
        self.document.finish().inspect_err(|_| log::warn!("a PDF could not be written")).ok()
    }
}

#[cfg(test)]
mod tests;
