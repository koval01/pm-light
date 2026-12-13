//! The page while nobody sees the window: of the tiles painted around what is in sight, only those in sight stay.

use super::{Ask, Band, SHOWN, moved, send, tiles};
use crate::App;

/// Whether `band` holds any of what is in sight.
const fn seen(band: Band, scrolled: u32, pane: u32) -> bool {
    band.top < scrolled.saturating_add(pane) && band.top.saturating_add(band.rows) > scrolled
}

/// Lets go of the tiles but for those in sight, so that the window has no hole when it is seen again.
pub fn rest(app: &App) {
    let gone = SHOWN.with_borrow_mut(|shown| {
        let (scrolled, pane) = (shown.scrolled, shown.pane());
        let gone: Vec<Band> = shown.tiles.iter().copied().filter(|band| !seen(*band, scrolled, pane)).collect();
        shown.tiles.retain(|band| !gone.contains(band));
        // Held still until the window is seen: a tile asked for now would bring back what was let go.
        shown.resting = true;
        gone
    });
    tiles::forget(&gone);
    moved(app);
    // What the thread had of it goes back once it is quiet, for which it has to be asked something.
    send(Ask::Rest);
}

/// The window is seen again: the tiles around what is in sight are painted.
pub fn wake(app: &App) {
    SHOWN.with_borrow_mut(|shown| shown.resting = false);
    moved(app);
}

#[cfg(test)]
mod tests;
