//! The mail's page drawn by Blitz inside the window, when the preferences choose it over the system's web view.
//!
//! A thread of its own holds the page: Blitz lays out and paints there, on the stack `pm_light_core::page` asks for,
//! and a panic in it ends only that thread. The window shows tiles of the page around what is in sight and moves them
//! as the page scrolls (`band.rs`): painting a screen takes tens of milliseconds, far more than a frame, so the tiles
//! the page goes towards are painted before they are reached. What changes the whole picture, a new page, a new width
//! or a selection, comes as the tiles in sight together, which take the place of all that were shown. Panels drawn
//! over the mail are the toolkit's own, as the page is, and need nothing done.

use crate::{App, actions, look, numbers, preferences};
use pm_light_core::page::{Cursor, STACK, Sight};
use slint::{ComponentHandle, Rgb8Pixel, SharedPixelBuffer, Weak};
use std::{
    cell::{Cell, RefCell},
    sync::mpsc,
};

mod band;
mod glide;
mod painter;
mod rest;
mod room;
mod scroll;
mod tiles;
use band::{Band, Way, band_top, in_sight, kept, next_tile};
pub use rest::{rest, wake};
use scroll::{glided, scroll_to, scrolled_at, stand, wheel};
pub use scroll::{scroll_page, wheel_speaks};
use tiles::{Tiles, as_row, put, taken};

/// How far a press may move and still be a click, in the screen's pixels.
const STILL: f64 = 4.0;

enum Ask {
    Open { html: String, sight: Sight, tiles: Tiles },
    Resize { sight: Sight, tiles: Tiles },
    Paint(Tiles),
    Hover { x: f64, y: f64 },
    Press { x: f64, y: f64, tiles: Tiles },
    Drag { x: f64, y: f64, tiles: Tiles },
    Click { x: f64, y: f64 },
    Copy,
    Rest,
    Close,
}

impl Ask {
    /// Asks of which only the last of a run matters.
    const fn kind(&self) -> Option<u8> {
        match self {
            Self::Resize { .. } => Some(0),
            Self::Paint { .. } => Some(1),
            Self::Hover { .. } => Some(2),
            Self::Drag { .. } => Some(3),
            _ => None,
        }
    }

    /// Asks after which nothing earlier matters.
    const fn starts_over(&self) -> bool {
        matches!(self, Self::Open { .. } | Self::Close)
    }
}

/// What the page in the window is: its number, its pane, its length, how far it is scrolled, and the tiles shown.
#[derive(Default)]
struct Shown {
    number: u64,
    sight: Option<Sight>,
    length: u32,
    scrolled: u32,
    /// Where it was scrolled before, which tells the way it goes.
    before: u32,
    /// The way the page went last: the tiles that way are painted first.
    way: Way,
    /// The tiles in the window, in the order of its model (`TILES`).
    tiles: Vec<Band>,
    /// What the tiles shown were painted as. A new page, width or selection paints them all again, as a later one.
    version: u64,
    /// The latest version asked for.
    asked: u64,
    /// Tiles were asked for and have not come yet.
    waiting: bool,
    /// Out of sight: nothing more is painted until the window is seen again.
    resting: bool,
    pressed: Option<(f64, f64)>,
    dragged: bool,
}

impl Shown {
    fn pane(&self) -> u32 {
        self.sight.map_or(1, |sight| sight.height)
    }

    /// The tiles in sight, as a new version that takes the place of all that are shown.
    fn whole(&mut self, length: Option<u32>) -> Tiles {
        self.asked = self.asked.wrapping_add(1);
        Tiles {
            number: self.number,
            version: self.asked,
            whole: true,
            bands: in_sight(self.scrolled, self.pane(), length),
        }
    }

    /// Waits for another page in this one's place, as long as it may be: the tiles to paint of it first.
    fn renewed(&mut self, number: u64, sight: Sight) -> Tiles {
        (self.number, self.sight, self.waiting, self.pressed) = (number, Some(sight), true, None);
        self.whole(None)
    }
}

thread_local! {
    static WORKER: RefCell<Option<mpsc::Sender<Ask>>> = const { RefCell::new(None) };
    static SHOWN: RefCell<Shown> = RefCell::new(Shown::default());
    static NEXT: Cell<u64> = const { Cell::new(0) };
}

/// Whether the preferences choose Blitz for HTML mail.
pub fn chosen() -> bool {
    preferences::get().mail_engine == 1
}

/// A count of the screen's pixels from a length of the toolkit's.
fn device(length: f32, scale: f32) -> u32 {
    crate::numbers::pixels(length * scale)
}

/// A length of the toolkit's from a count of the screen's pixels.
fn logical(pixels: u32, scale: f32) -> f32 {
    crate::numbers::float(pixels.min(u32::from(u16::MAX))) / scale.max(f32::EPSILON)
}

fn sight_of(app: &App) -> Sight {
    let scale = app.window().scale_factor();
    Sight {
        width: device(app.get_body_width(), scale).max(1),
        height: device(app.get_body_height(), scale).max(1),
        scale: f64::from(scale) * f64::from(look::mail_text()),
    }
}

/// The thread that holds the page, made at the first need and again after a panic ended it.
fn send(ask: Ask) {
    let ask = match WORKER.with_borrow(Clone::clone) {
        Some(worker) => match worker.send(ask) {
            Ok(()) => return,
            Err(mpsc::SendError(ask)) => {
                log::warn!("the mail's page thread had ended, and starts again");
                WORKER.set(None);
                ask
            }
        },
        None => ask,
    };
    start();
    if let Some(worker) = WORKER.with_borrow(Clone::clone) {
        let _ = worker.send(ask);
    }
}

fn start() {
    let (asks, taken) = mpsc::channel();
    let started =
        std::thread::Builder::new().name("mail page".into()).stack_size(STACK).spawn(move || painter::work(&taken));
    match started {
        Ok(_) => WORKER.set(Some(asks)),
        Err(error) => log::error!("no thread for the mail's page: {}", error.kind()),
    }
}

/// Starts the thread and finds the fonts ahead, so that the first mail opens like any other.
pub fn warm_up() {
    if WORKER.with_borrow(Option::is_none) {
        start();
    }
}

/// What came back from the page's thread, on the window's.
enum Told {
    Drawn { tiles: Tiles, length: u32, pixels: Vec<SharedPixelBuffer<Rgb8Pixel>> },
    Refused { number: u64 },
    Cursor(Cursor),
    Link(String),
    Copied(String),
}

fn tell(told: Told) {
    let _ = slint::invoke_from_event_loop(move || heard(told));
}

/// The asks of a batch that still matter, in order: nothing before the last opening or closing, and of each kind that
/// only its last counts for, only that one.
fn latest(batch: Vec<Ask>) -> Vec<Ask> {
    let mut kept = Vec::new();
    let mut seen = [false; 4];
    for ask in batch.into_iter().rev() {
        let starts_over = ask.starts_over();
        let repeated = ask
            .kind()
            .and_then(|kind| seen.get_mut(usize::from(kind)))
            .is_some_and(|seen| std::mem::replace(seen, true));
        if !repeated {
            kept.push(ask);
        }
        if starts_over {
            break;
        }
    }
    kept.reverse();
    kept
}

fn heard(told: Told) {
    let Some(app) = actions::main_window() else { return };
    match told {
        Told::Drawn { tiles, length, pixels } => {
            match taken(&tiles, length) {
                Some(whole) => {
                    put(whole, &tiles.bands, pixels);
                    app.set_page_drawn(true);
                    app.set_page_coming(false);
                }
                // A tile of a version gone: the tiles of this one are asked for in its place.
                None if SHOWN.with_borrow(|shown| shown.number != tiles.number) => return,
                None => {}
            }
            moved(&app);
        }
        Told::Refused { number } => {
            if SHOWN.with_borrow(|shown| shown.number == number) {
                app.set_page_drawn(false);
                app.set_page_coming(false);
                show_as_text(&app);
            }
        }
        Told::Cursor(cursor) => app.set_page_cursor(match cursor {
            Cursor::Default => 0,
            Cursor::Pointer => 1,
            Cursor::Text => 2,
        }),
        Told::Link(link) => crate::outside::open_link(&link),
        Told::Copied(text) => app.invoke_copy_text(text.into()),
    }
}

/// A mail Blitz refused, too deep, large or long for it, as plain text, as the cleaner shows one past its limits.
fn show_as_text(app: &App) {
    use slint::{ModelRc, VecModel};
    let Some(message) = crate::view::OPEN.lock().clone() else { return };
    let text = pm_light_core::text::to_text(&message.safe_body);
    let lines: Vec<crate::BodyLine> = crate::view::lines_of(&text)
        .into_iter()
        .map(|(text, link)| crate::BodyLine { text: text.into(), link: link.into() })
        .collect();
    app.set_plain(true);
    app.set_lines(ModelRc::from(std::rc::Rc::new(VecModel::from(lines))));
}

/// Where the tiles go as the page moves: what has gone too far is let go, each tile stands where the scroll says,
/// and the next one missing is asked for.
fn moved(app: &App) {
    let scale = app.window().scale_factor();
    let (gone, places, ask) = SHOWN.with_borrow_mut(|shown| {
        let pane = shown.pane();
        shown.scrolled = shown.scrolled.min(shown.length.saturating_sub(pane));
        if shown.scrolled != shown.before {
            shown.way = if shown.scrolled < shown.before { Way::Up } else { Way::Down };
            shown.before = shown.scrolled;
        }
        let (scrolled, length, way) = (shown.scrolled, shown.length, shown.way);
        app.set_page_length(logical(length, scale));
        app.set_page_share(numbers::share(u64::from(scrolled), u64::from(length.saturating_sub(pane))));
        let gone: Vec<Band> =
            shown.tiles.iter().copied().filter(|band| !kept(*band, scrolled, pane, length, way)).collect();
        shown.tiles.retain(|band| !gone.contains(band));
        let places: Vec<(i32, f32, f32)> = shown
            .tiles
            .iter()
            .map(|band| (as_row(band.top), band_top(band.top, scrolled, scale), logical(band.rows, scale)))
            .collect();
        if shown.waiting || shown.resting {
            return (gone, places, None);
        }
        let ask = next_tile(&shown.tiles, scrolled, pane, length, way).map(|band| {
            shown.waiting = true;
            Ask::Paint(Tiles { number: shown.number, version: shown.version, whole: false, bands: vec![band] })
        });
        (gone, places, ask)
    });
    tiles::forget(&gone);
    tiles::place(&places);
    if let Some(ask) = ask {
        send(ask);
    }
}

/// The reader's page around a cleaned mail, with what Blitz needs written out for it.
pub fn page_of(number: u64, html: &str, dark: Option<&crate::mail_view::Dark>) -> String {
    let hinted = pm_light_core::html::hints::hints(html);
    let style = format!("{}{}", pm_light_core::page::READER_STYLE, hinted.style);
    crate::mail_view::document(number, &hinted.html, &style, dark)
}

/// Draws a new mail. It appears when its first band has been painted.
pub fn show(app: &App, html: &str) {
    let number = NEXT.get().wrapping_add(1);
    NEXT.set(number);
    let sight = sight_of(app);
    let page = page_of(number, html, crate::mail_view::dark(app).as_ref());
    SHOWN.set(Shown::default());
    let tiles = SHOWN.with_borrow_mut(|shown| shown.renewed(number, sight));
    tiles::clear();
    stand(app);
    app.set_page_drawn(false);
    app.set_page_coming(true);
    app.set_page_cursor(0);
    send(Ask::Open { html: page, sight, tiles });
}

/// Draws the mail on screen anew. The page that is there stays, where it was scrolled to, until this one is painted.
pub fn replace(app: &App, html: &str) {
    if !app.get_page_drawn() {
        return show(app, html);
    }
    let number = NEXT.get().wrapping_add(1);
    NEXT.set(number);
    let sight = sight_of(app);
    let tiles = SHOWN.with_borrow_mut(|shown| shown.renewed(number, sight));
    send(Ask::Open { html: page_of(number, html, crate::mail_view::dark(app).as_ref()), sight, tiles });
}

/// The pane moved or changed size, or the scale did: laid out again for a new width.
pub fn place(app: &App) {
    let sight = sight_of(app);
    let ask = SHOWN.with_borrow_mut(|shown| {
        if shown.sight == Some(sight) || shown.sight.is_none() {
            return None;
        }
        shown.sight = Some(sight);
        shown.waiting = true;
        let length = Some(shown.length).filter(|length| *length > 0);
        Some(Ask::Resize { sight, tiles: shown.whole(length) })
    });
    if let Some(ask) = ask {
        send(ask);
    }
}

/// A point of the pane, in the toolkit's lengths, as a point of the page in the screen's pixels.
fn on_page(app: &App, x: f32, y: f32) -> (f64, f64) {
    let scale = app.window().scale_factor();
    let scrolled = SHOWN.with_borrow(|shown| shown.scrolled);
    (f64::from(x * scale), f64::from(y * scale) + f64::from(scrolled))
}

fn pointer(app: &App, what: i32, main_button: bool, x: f32, y: f32) {
    let (x, y) = on_page(app, x, y);
    // What the press or the drag selects is painted over the tiles in sight, which take the place of all shown.
    let tiles = || {
        SHOWN.with_borrow_mut(|shown| {
            let length = Some(shown.length).filter(|length| *length > 0);
            shown.whole(length)
        })
    };
    match what {
        0 if main_button => {
            SHOWN.with_borrow_mut(|shown| {
                shown.pressed = Some((x, y));
                shown.dragged = false;
            });
            send(Ask::Press { x, y, tiles: tiles() });
        }
        1 if main_button => {
            let (pressed, dragged) = SHOWN.with_borrow_mut(|shown| (shown.pressed.take(), shown.dragged));
            if pressed.is_some() && !dragged {
                send(Ask::Click { x, y });
            }
        }
        2 => {
            let pressed = SHOWN.with_borrow_mut(|shown| {
                let far = shown.pressed.is_some_and(|(px, py)| (px - x).abs() > STILL || (py - y).abs() > STILL);
                shown.dragged |= far;
                shown.pressed.is_some() && shown.dragged
            });
            send(if pressed { Ask::Drag { x, y, tiles: tiles() } } else { Ask::Hover { x, y } });
        }
        3 => SHOWN.with_borrow_mut(|shown| shown.pressed = None),
        _ => {}
    }
}

/// Hands the window's events for the page to it.
pub fn wire(app: &App) {
    let weak: Weak<App> = app.as_weak();
    app.on_page_wheel({
        let weak = weak.clone();
        move |_dx, dy| {
            if let Some(app) = weak.upgrade() {
                wheel(&app, dy);
            }
        }
    });
    app.on_page_pointer(move |what, main_button, x, y| {
        if let Some(app) = weak.upgrade() {
            pointer(&app, what, main_button, x, y);
        }
    });
    let weak = app.as_weak();
    app.on_page_scroll_to(move |share| {
        let Some(app) = weak.upgrade() else { return };
        let to =
            SHOWN.with_borrow(|shown| scrolled_at(share, shown.length, shown.sight.map_or(0, |sight| sight.height)));
        scroll_to(&app, to);
    });
    let weak = app.as_weak();
    app.on_page_glided(move || {
        if let Some(app) = weak.upgrade() {
            glided(&app);
        }
    });
    app.on_page_copy_asked(|| send(Ask::Copy));
    app.set_page_tiles(tiles::model());
}

/// Out of sight, and the page let go: nothing of a mail stays on the thread.
pub fn close() {
    NEXT.set(NEXT.get().wrapping_add(1));
    SHOWN.set(Shown { number: NEXT.get(), ..Shown::default() });
    if let Some(app) = actions::main_window() {
        stand(&app);
        app.set_page_drawn(false);
        app.set_page_coming(false);
    }
    tiles::clear();
    if WORKER.with_borrow(Option::is_some) {
        send(Ask::Close);
    }
}

/// Whether a page is drawn in the window now. For checks.
pub fn on_screen() -> bool {
    actions::main_window().is_some_and(|app| app.get_page_drawn())
}

#[cfg(test)]
mod tests;
