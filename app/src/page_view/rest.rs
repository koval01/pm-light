//! The page while nobody sees the window: of the band painted around what is in sight, only what is in sight stays.

use super::{Ask, Band, SHOWN, moved, send};
use crate::App;
use slint::{Image, Rgb8Pixel, SharedPixelBuffer};

/// What is in sight of `band`, and nothing where that is already all of it.
fn in_sight(band: Band, scrolled: u32, pane: u32) -> Option<Band> {
    let end = band.top.saturating_add(band.rows);
    let top = scrolled.clamp(band.top, end);
    let rows = end.min(scrolled.saturating_add(pane)).saturating_sub(top);
    (rows > 0 && rows < band.rows).then_some(Band { top, rows })
}

/// The rows of `part` out of the picture of `band`.
fn cut(picture: &SharedPixelBuffer<Rgb8Pixel>, band: Band, part: Band) -> Option<SharedPixelBuffer<Rgb8Pixel>> {
    let width = usize::try_from(picture.width()).ok()?;
    let from = usize::try_from(part.top.checked_sub(band.top)?).ok()?.checked_mul(width)?;
    let to = from.checked_add(usize::try_from(part.rows).ok()?.checked_mul(width)?)?;
    let rows = picture.as_slice().get(from..to)?;
    let mut kept = SharedPixelBuffer::<Rgb8Pixel>::new(picture.width(), part.rows);
    kept.make_mut_slice().copy_from_slice(rows);
    Some(kept)
}

/// Lets go of the band but for what is in sight, so that the window has no hole when it is seen again.
pub fn rest(app: &App) {
    let Some(picture) = app.get_page_band().to_rgb8() else { return };
    let kept = SHOWN.with_borrow_mut(|shown| {
        let part = in_sight(shown.band, shown.scrolled, shown.sight?.height)?;
        let kept = cut(&picture, shown.band, part)?;
        // Held still until the window is seen: a band asked for now would bring back what was let go.
        (shown.band, shown.waiting) = (part, true);
        Some(kept)
    });
    let Some(kept) = kept else { return };
    app.set_page_band(Image::from_rgb8(kept));
    moved(app);
    // What the thread had of it goes back once it is quiet, for which it has to be asked something.
    send(Ask::Rest);
}

/// The window is seen again: the band is painted around what is in sight.
pub fn wake(app: &App) {
    SHOWN.with_borrow_mut(|shown| shown.waiting = false);
    moved(app);
}

#[cfg(test)]
mod tests;
