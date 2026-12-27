//! A page put on paper: what Blitz would paint into pixels goes into a PDF as letters, lines and pictures, by krilla.
//!
//! It makes no connection and reads no file: letters come from the fonts the page was laid out with, pictures as the
//! points Blitz made of them. What paper has no way to show is left out: a box's blurred shadow and masks. A page with
//! anything else blurred, which may be words, gives no file at all.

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
    surface::Surface,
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
    /// Pictures are drawn without their colours.
    grey: bool,
    /// Something that may be words was left out.
    lost: bool,
}

/// One sheet, while pages are put on it.
pub struct Sheet<'s, 'd> {
    surface: &'s mut Surface<'d>,
    faces: &'s mut Faces,
    grey: bool,
    lost: &'s mut bool,
}

impl Pdf {
    /// One whose pictures lose their colours when `grey`.
    #[must_use]
    pub fn new(grey: bool) -> Self {
        Self { grey, ..Self::default() }
    }

    /// A sheet of `width` by `height` points, filled by `fill`. False when it has no size, and nothing is filled.
    pub fn sheet(&mut self, (width, height): (f64, f64), fill: impl FnOnce(&mut Sheet<'_, '_>)) -> bool {
        let Some(settings) = PageSettings::from_wh(narrow(width), narrow(height)) else { return false };
        let mut sheet = self.document.start_page_with(settings);
        let mut surface = sheet.surface();
        fill(&mut Sheet { surface: &mut surface, faces: &mut self.faces, grey: self.grey, lost: &mut self.lost });
        true
    }

    /// The file. Nothing when krilla could not write it, or when words may be missing in it.
    #[must_use]
    pub fn finish(self) -> Option<Vec<u8>> {
        if self.lost {
            log::info!("something blurred on a page keeps it from being a PDF");
            return None;
        }
        self.document.finish().inspect_err(|_| log::warn!("a PDF could not be written")).ok()
    }
}

impl Sheet<'_, '_> {
    /// Puts `rows` of `page` at `place`. Rows with no height put nothing there.
    pub fn put(&mut self, page: &mut Page, rows: Rows, place: Place) {
        let surface = &mut *self.surface;
        let words = Words::of(&page.document);
        let scale = POINTS_TO_A_PIXEL / page.sight.scale;
        let mut window = PathBuilder::new();
        let size = (f64::from(page.sight.width) * scale, f64::from(rows.count) * scale);
        if let Some(area) = Rect::from_xywh(narrow(place.left), narrow(place.top), narrow(size.0), narrow(size.1)) {
            window.push_rect(area);
        }
        let Some(window) = window.finish() else { return };
        surface.push_clip_path(&window, &FillRule::NonZero);
        surface.push_transform(&Transform::from_row(
            narrow(scale),
            0.0,
            0.0,
            narrow(scale),
            narrow(place.left),
            narrow(place.top),
        ));
        let mut painter = Painter::new(surface, self.faces, &words, self.grey);
        page.paint_into(&mut painter, rows);
        painter.end();
        *self.lost |= painter.lost;
        self.surface.pop();
        self.surface.pop();
    }
}

#[cfg(test)]
mod tests;
