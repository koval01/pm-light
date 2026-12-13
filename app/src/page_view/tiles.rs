//! The tiles of the page in the window: what the page's thread painted, taken in when it is still of the page shown,
//! and kept in the window's model where the scroll puts it.

use super::{Band, SHOWN};
use crate::PageTile;
use slint::{Image, Model, ModelRc, Rgb8Pixel, SharedPixelBuffer, VecModel};
use std::rc::Rc;

thread_local! {
    /// The pictures of the tiles, as the window shows them.
    static TILES: Rc<VecModel<PageTile>> = Rc::new(VecModel::default());
}

/// Tiles to paint of the page numbered `number`, as `version` of it: `whole` when they take the place of all shown.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tiles {
    pub number: u64,
    pub version: u64,
    pub whole: bool,
    pub bands: Vec<Band>,
}

/// Takes in tiles that were painted, unless they are of a page since let go, or older than those shown. Answers
/// whether they take the place of all that were shown.
pub fn taken(tiles: &Tiles, length: u32) -> Option<bool> {
    SHOWN.with_borrow_mut(|shown| {
        if shown.number != tiles.number {
            return None;
        }
        // Whatever comes ends the wait: a drag that selects nothing new asks for tiles that never come.
        shown.waiting = false;
        let fits = if tiles.whole { tiles.version >= shown.version } else { tiles.version == shown.version };
        if !fits {
            return None;
        }
        shown.length = length;
        if tiles.whole {
            shown.version = tiles.version;
            shown.tiles.clear();
        }
        for band in &tiles.bands {
            shown.tiles.retain(|kept| kept.top != band.top);
            shown.tiles.push(*band);
        }
        Some(tiles.whole)
    })
}

/// The pictures of tiles taken in, where they stand in `SHOWN`: a whole set in place of all, each tile in place of
/// one at its top.
pub fn put(whole: bool, bands: &[Band], pixels: Vec<SharedPixelBuffer<Rgb8Pixel>>) {
    TILES.with(|model| {
        if whole {
            model.set_vec(Vec::new());
        }
        for (band, pixels) in bands.iter().zip(pixels) {
            if let Some(at) = at(model, as_row(band.top)) {
                model.remove(at);
            }
            model.push(PageTile { top: as_row(band.top), image: Image::from_rgb8(pixels), ..PageTile::default() });
        }
    });
}

/// A row of the page as the window's model holds it.
pub fn as_row(row: u32) -> i32 {
    i32::try_from(row).unwrap_or(i32::MAX)
}

/// The model the window draws the tiles from.
pub fn model() -> ModelRc<PageTile> {
    TILES.with(|model| ModelRc::from(model.clone()))
}

/// No tile in the window.
pub fn clear() {
    TILES.with(|model| model.set_vec(Vec::new()));
}

/// Where in the model the tile that starts at row `top` is.
fn at(model: &VecModel<PageTile>, top: i32) -> Option<usize> {
    (0..model.row_count()).find(|at| model.row_data(*at).is_some_and(|tile| tile.top == top))
}

/// Lets go of the pictures of `gone`.
pub fn forget(gone: &[Band]) {
    TILES.with(|model| {
        for band in gone {
            if let Some(at) = at(model, as_row(band.top)) {
                model.remove(at);
            }
        }
    });
}

/// Stands each tile where the scroll puts it: its top in the pane and its height, by the row it starts at.
pub fn place(places: &[(i32, f32, f32)]) {
    TILES.with(|model| {
        for at in 0..model.row_count() {
            let Some(mut tile) = model.row_data(at) else { continue };
            if let Some((_, y, height)) = places.iter().find(|(top, ..)| *top == tile.top) {
                (tile.y, tile.height) = (*y, *height);
                model.set_row_data(at, tile);
            }
        }
    });
}
