//! The page's own thread: it lays the mail out, paints the tiles asked for, and answers where the pointer is.

use super::{Ask, Band, Tiles, Told, latest, room, tell};
use pm_light_core::page::{Cursor, Fonts, Page, TALLEST_BAND};
use std::sync::mpsc;

/// Takes the window's asks until it lets the thread go.
pub fn work(asks: &mpsc::Receiver<Ask>) {
    let fonts = Fonts::system();
    let mut page: Option<(u64, Page)> = None;
    let mut cursor = Cursor::Default;
    loop {
        let tidy = || {
            if page.is_none() {
                fonts.rest();
            }
            crate::memory::give_back();
        };
        let Some(first) = room::next(asks, room::QUIET, tidy) else { return };
        let mut batch = vec![first];
        batch.extend(asks.try_iter());
        for ask in latest(batch) {
            match ask {
                Ask::Open { html, sight, tiles } => {
                    page = None;
                    match Page::open(&html, &fonts, sight) {
                        Ok(opened) => {
                            log::info!("a mail's page laid out by Blitz, {} pixels high", opened.height());
                            page = Some((tiles.number, opened));
                            paint(&mut page, &tiles);
                        }
                        Err(refused) => {
                            log::info!("a mail's page refused by Blitz: {refused:?}");
                            tell(Told::Refused { number: tiles.number });
                        }
                    }
                }
                Ask::Resize { sight, tiles } => {
                    if let Some((_, open)) = page.as_mut().filter(|(open, _)| *open == tiles.number) {
                        open.resize(sight);
                    }
                    paint(&mut page, &tiles);
                }
                Ask::Paint(tiles) => paint(&mut page, &tiles),
                Ask::Hover { x, y } => {
                    if let Some((_, open)) = page.as_mut() {
                        let now = open.cursor_at(x, y);
                        if now != cursor {
                            cursor = now;
                            tell(Told::Cursor(now));
                        }
                    }
                }
                Ask::Press { x, y, tiles } => {
                    if let Some((_, open)) = page.as_mut().filter(|(open, _)| *open == tiles.number) {
                        open.press(x, y);
                        paint(&mut page, &tiles);
                    }
                }
                Ask::Drag { x, y, tiles } => {
                    if let Some((_, open)) = page.as_mut().filter(|(open, _)| *open == tiles.number)
                        && open.drag(x, y)
                    {
                        paint(&mut page, &tiles);
                    }
                }
                Ask::Click { x, y } => {
                    if let Some(link) = page.as_ref().and_then(|(_, open)| open.link_at(x, y)) {
                        tell(Told::Link(link));
                    }
                }
                Ask::Copy => {
                    if let Some(text) = page.as_ref().and_then(|(_, open)| open.selected_text()) {
                        tell(Told::Copied(text));
                    }
                }
                Ask::Rest => {}
                Ask::Close => page = None,
            }
        }
    }
}

/// Paints `tiles` of the page, if it is the one held, within its length, and sends them to the window together.
pub fn paint(page: &mut Option<(u64, Page)>, tiles: &Tiles) {
    let Some((held, open)) = page.as_mut() else { return };
    if *held != tiles.number {
        return;
    }
    let length = open.height();
    let width = open.sight().width.max(1);
    let mut bands = Vec::new();
    let mut pixels = Vec::new();
    for band in &tiles.bands {
        let rows = band.rows.min(length.saturating_sub(band.top)).min(TALLEST_BAND);
        if rows == 0 {
            continue;
        }
        let rgba = open.paint(band.top, rows);
        pixels.push(room::opaque(&rgba, width, rows));
        bands.push(Band { top: band.top, rows });
    }
    let tiles = Tiles { bands, ..*tiles };
    tell(Told::Drawn { tiles, length, pixels });
}
