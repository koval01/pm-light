//! The part of a page that is painted: a screen above and below what is in sight.

use super::logical;
use proton_core::page::TALLEST_BAND;

/// Rows of the page, in the screen's pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Band {
    pub top: u32,
    pub rows: u32,
}

/// Where the band starts, from the top of the pane. The difference first: a long mail at two pixels to a point is past
/// what either count alone may be, and the band then stood still at its own top.
pub fn band_top(top: u32, scrolled: u32, scale: f32) -> f32 {
    if top >= scrolled { logical(top - scrolled, scale) } else { -logical(scrolled - top, scale) }
}

/// The band to paint for a page scrolled to `scrolled`: a screen above and below the pane, within the page.
pub fn band_around(scrolled: u32, pane: u32, length: u32) -> Band {
    let rows = pane.saturating_mul(3).clamp(1, TALLEST_BAND);
    let top = scrolled.saturating_sub(pane).min(length.saturating_sub(rows));
    Band { top, rows: rows.min(length.saturating_sub(top)).max(1) }
}

/// Whether the band no longer holds what is in sight with half a screen to spare, where there is more page.
pub const fn runs_out(band: Band, scrolled: u32, pane: u32, length: u32) -> bool {
    let (start, end) = (band.top, band.top.saturating_add(band.rows));
    let spare = pane / 2;
    let short_above = start > 0 && scrolled < start.saturating_add(spare);
    let short_below = end < length && scrolled.saturating_add(pane).saturating_add(spare) > end;
    short_above || short_below
}
