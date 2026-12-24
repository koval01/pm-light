//! The parts of a page that are painted: tiles a third of a screen tall, those in sight first, then those the page is
//! going towards. A band of three screens took a tenth of a second to paint whole, and a quick flick of a trackpad
//! passed its end before the next came: the pane showed nothing there for a moment. A tile takes a frame or two, and
//! one painted is kept while it is near.

use super::logical;
use pm_light_core::page::TALLEST_BAND;

/// Rows of the page, in the screen's pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Band {
    pub top: u32,
    pub rows: u32,
}

/// The way the page last went, which the tiles are painted ahead of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Way {
    #[default]
    Down,
    Up,
}

/// The shortest and tallest tile, in the screen's pixels.
const LEAST_TILE: u32 = 128;
const MOST_TILE: u32 = 1024;

/// Where the band starts, from the top of the pane. The difference first: a long mail at two pixels to a point is past
/// what either count alone may be, and the band then stood still at its own top.
pub fn band_top(top: u32, scrolled: u32, scale: f32) -> f32 {
    if top >= scrolled { logical(top - scrolled, scale) } else { -logical(scrolled - top, scale) }
}

/// How tall the tiles of a pane are: a third of it, so that what is in sight is a few of them.
pub fn tile_rows(pane: u32) -> u32 {
    (pane / 3).clamp(LEAST_TILE, MOST_TILE).min(TALLEST_BAND)
}

/// The tiles of the grid over rows `from` to `to`, top first, within a page `length` rows long.
pub fn tiles_over(from: u32, to: u32, tile: u32, length: u32) -> Vec<Band> {
    let to = to.min(length);
    let mut tiles = Vec::new();
    if tile == 0 || from >= to {
        return tiles;
    }
    let mut top = from / tile * tile;
    while top < to {
        tiles.push(Band { top, rows: tile.min(length - top) });
        top = top.saturating_add(tile);
    }
    tiles
}

/// The tiles in sight, top first. A page whose length is not known yet is taken to go on.
pub fn in_sight(scrolled: u32, pane: u32, length: Option<u32>) -> Vec<Band> {
    tiles_over(scrolled, scrolled.saturating_add(pane), tile_rows(pane), length.unwrap_or(u32::MAX))
}

/// The rows painted around what is in sight: half a screen behind, and a screen ahead, the way the page goes.
pub const fn reach(scrolled: u32, pane: u32, length: u32, way: Way) -> (u32, u32) {
    let (behind, ahead) = (pane / 2, pane);
    let (above, below) = if matches!(way, Way::Up) { (ahead, behind) } else { (behind, ahead) };
    let end = scrolled.saturating_add(pane).saturating_add(below);
    (scrolled.saturating_sub(above), if end < length { end } else { length })
}

/// The next tile to paint that `have` lacks: one in sight, the nearest the way the page goes first, then the nearest
/// ahead, then the nearest behind.
pub fn next_tile(have: &[Band], scrolled: u32, pane: u32, length: u32, way: Way) -> Option<Band> {
    let tile = tile_rows(pane);
    let (from, to) = reach(scrolled, pane, length, way);
    let sight_end = scrolled.saturating_add(pane);
    let mut sight = tiles_over(scrolled, sight_end, tile, length);
    let mut above = tiles_over(from, scrolled, tile, length);
    let below = tiles_over(sight_end, to, tile, length);
    // Nearest first: above what is in sight the nearest is the lowest.
    above.reverse();
    let order: Vec<Band> = if way == Way::Up {
        sight.reverse();
        sight.into_iter().chain(above).chain(below).collect()
    } else {
        sight.into_iter().chain(below).chain(above).collect()
    };
    order.into_iter().find(|wanted| !have.contains(wanted))
}

/// Whether a tile painted is still near enough to keep: within the rows painted around what is in sight, and a tile
/// beyond, so that a page that turns back finds what it just left.
pub fn kept(band: Band, scrolled: u32, pane: u32, length: u32, way: Way) -> bool {
    let tile = tile_rows(pane);
    let (from, to) = reach(scrolled, pane, length, way);
    band.top < to.saturating_add(tile) && band.top.saturating_add(band.rows) > from.saturating_sub(tile)
}
