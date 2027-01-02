//! The window a printout stands in on Windows. The web engine puts its print panel inside the page, so a page out of
//! sight has its panel out of sight too. Nothing says when that panel closes: the person closes this window.

use super::{MADE, go_away};
use crate::{App, PrintPageWindow, actions, look, modal};
use slint::{ComponentHandle, Timer};
use std::{cell::RefCell, time::Duration};
use wry::Rect;

const WIDTH: f32 = 860.0;
const HEIGHT: f32 = 640.0;
/// For the window to draw itself before the engine starts, which holds its thread: seconds long the first time, and on
/// Windows Server 2025 the window stood blank for them.
const DRAWS: Duration = Duration::from_millis(100);

thread_local! {
    static OPEN: RefCell<Option<PrintPageWindow>> = const { RefCell::new(None) };
}

/// Runs `then` with the window, opened if it is not there, once a webview can go into it. A printout given up meanwhile
/// is none.
pub fn with(app: &App, then: impl FnOnce(&PrintPageWindow) + 'static) {
    let made = MADE.get();
    let Some(window) = opened(app) else { return };
    modal::after_show(&window, move |window| {
        Timer::single_shot(DRAWS, move || {
            if MADE.get() == made {
                then(&window);
            }
        });
    });
}

fn opened(app: &App) -> Option<PrintPageWindow> {
    if let Some(window) = OPEN.with_borrow(|open| open.as_ref().map(ComponentHandle::clone_strong)) {
        return Some(window);
    }
    let window = modal::over(app.window(), PrintPageWindow::new).ok()?;
    look::dress(&window.global::<crate::Theme>());
    window.on_dismissed(go_away);
    window.on_moved(super::place_page);
    window.window().on_close_requested(|| {
        go_away();
        slint::CloseRequestResponse::KeepWindowShown
    });
    window.window().set_size(modal::fitted(app, WIDTH, HEIGHT));
    let _ = window.show();
    let parent = app.as_weak();
    modal::after_show(&window, move |window| {
        if let Some(app) = parent.upgrade() {
            modal::present(app.window(), window.window());
        }
        window.invoke_begin();
    });
    OPEN.set(Some(window.clone_strong()));
    Some(window)
}

/// The toolkit's lengths grow with the zoom, and the system's do not.
pub fn bounds(window: &PrintPageWindow) -> Rect {
    let length = |value: f32| f64::from(value) * look::zoom();
    crate::webviews::area(
        "printing",
        length(window.get_page_x()),
        length(window.get_page_y()),
        length(window.get_page_width()),
        length(window.get_page_height()),
    )
}

/// The page's place in the window now, when there is one.
pub fn place() -> Option<Rect> {
    OPEN.with_borrow(|open| open.as_ref().map(bounds))
}

/// Called once the webview in it is gone.
pub fn close() {
    let Some(window) = OPEN.take() else { return };
    if let Some(app) = actions::main_window() {
        modal::dismiss(app.window(), window.window());
    }
    let _ = window.hide();
    Timer::single_shot(Duration::ZERO, move || drop(window));
}
