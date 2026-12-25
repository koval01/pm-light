//! The mail's picture drawn by Blitz, in the app itself, on a thread that ends with it.
//!
//! The heading and the mail are two pages, one painted above the other: Blitz has no shadow roots, and in one page a
//! mail's own styles could change who it says it is from.

use super::{Picture, SCALE, TALLEST, WIDTH, scale_for};
use crate::{guard, numbers, page_view};
use image::{ImageFormat, RgbaImage};
use pm_light_core::{
    page::{Fonts, Page, STACK, Sight},
    print::PrintDocument,
};
use std::io::Cursor;

/// Rows painted at once: the renderer needs as much again as what it paints.
const BAND: u32 = 2_048;
/// The window a mail measures itself by, in points, where it asks for a share of one (`vh`).
const PANE: f64 = 800.0;
/// The heading stands as far from the edge as the mail does (`mail_view::document`). Its line is a quarter of a
/// millimetre on paper, and Blitz drops one thinner than a pixel at every other place it may fall.
const HEAD_STYLE: &str = "html{background:#fff}body{margin:0;padding:20px 22px 0;color:#000;font:14px system-ui,sans-serif;overflow-wrap:break-word}.print-head hr{border-top-width:1px}";

/// Draws the first mail of `prepared` and hands it to `then` on the window's thread: nothing when Blitz does not take
/// the mail or fails on it. False when no thread could be had, and `then` is never called.
pub fn draw(prepared: PrintDocument, then: impl FnOnce(Option<Picture>) + Send + 'static) -> bool {
    let work = move || {
        let picture = guard::contain("the mail picture", || drawn(&prepared, &Fonts::system())).flatten();
        crate::memory::give_back();
        let _ = slint::invoke_from_event_loop(move || then(picture));
    };
    std::thread::Builder::new().name("mail picture".into()).stack_size(STACK).spawn(work).is_ok()
}

fn sight(scale: f64) -> Sight {
    Sight { width: numbers::row(WIDTH * scale), height: numbers::row(PANE * scale), scale }
}

/// The pages of the picture, from the top down.
fn pages(prepared: &PrintDocument, fonts: &Fonts) -> Option<Vec<Page>> {
    let part = prepared.parts.first()?;
    let head = format!(
        r#"<!doctype html><html><head><meta charset="utf-8"><meta http-equiv="x-dns-prefetch-control" content="off"><style>{}{HEAD_STYLE}</style></head><body>{}</body></html>"#,
        prepared.fit, part.head
    );
    let open = |html: &str| {
        Page::open(html, fonts, sight(SCALE))
            .inspect_err(|refused| log::info!("a mail's picture refused by Blitz: {refused:?}"))
            .ok()
    };
    Some(vec![open(&head)?, open(&page_view::page_of(0, &part.html, None))?])
}

/// The heading over the mail, `TALLEST` high at most.
fn drawn(prepared: &PrintDocument, fonts: &Fonts) -> Option<Picture> {
    let mut pages = pages(prepared, fonts)?;
    let height = |pages: &[Page]| pages.iter().map(|page| f64::from(page.height())).sum::<f64>();
    let scale = scale_for(WIDTH, (height(&pages) / SCALE).min(TALLEST));
    for page in &mut pages {
        page.resize(sight(scale));
    }
    let most = numbers::row(TALLEST * scale);
    let cut = height(&pages) > f64::from(most);
    let mut rgba = Vec::new();
    let mut left = most;
    for page in &mut pages {
        let end = page.height().min(left);
        left -= end;
        let mut top = 0;
        while top < end {
            let rows = BAND.min(end - top);
            rgba.extend(page.paint(top, rows));
            top += rows;
        }
    }
    let mut png = Vec::new();
    RgbaImage::from_raw(sight(scale).width, most - left, rgba)?
        .write_to(&mut Cursor::new(&mut png), ImageFormat::Png)
        .ok()?;
    Some(Picture { png, cut })
}

#[cfg(test)]
mod tests;
