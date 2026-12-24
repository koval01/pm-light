//! The journal as text to read and copy, in a window of its own. Never over the lock: whoever
//! stands at a locked app need not learn what it did.

use crate::{App, Auth, JournalWindow, actions, auth, look, modal};
use pm_light_core::{
    journal::{self, Record},
    timing,
};
use slint::{ComponentHandle, LogicalSize, Timer, winit_030::WinitWindowAccessor};
use std::{cell::RefCell, time::Duration};

const SHOWN: usize = 500;
const WIDTH: f32 = 720.0;
const HEIGHT: f32 = 480.0;

thread_local! {
    static OPEN: RefCell<Option<JournalWindow>> = const { RefCell::new(None) };
}

/// Newest last, as a log is read. `records` come newest first.
pub fn text_of<'a>(records: impl DoubleEndedIterator<Item = &'a Record>) -> String {
    let lines: Vec<String> = records
        .rev()
        .map(|record| {
            let time = timing::precise_text(i64::try_from(record.time).unwrap_or(0));
            format!("{time} {} {}: {}", record.level, record.area, record.text)
        })
        .collect();
    lines.join("\n")
}

fn show_records(window: &JournalWindow) {
    window.set_text(text_of(journal::read(SHOWN).iter()).into());
    window.invoke_to_end();
}

fn window() -> Option<JournalWindow> {
    OPEN.with_borrow(|open| open.as_ref().map(ComponentHandle::clone_strong))
}

/// Asked for again, it is read again and comes to the front. Not modal: what failed can be tried beside it.
pub fn open() {
    let Some(app) = actions::main_window() else { return };
    if crate::checks::refuses("the journal's window") || !auth::offers_journal(app.global::<Auth>().get_step()) {
        return;
    }
    if let Some(window) = window() {
        show_records(&window);
        window.window().with_winit_window(slint::winit_030::winit::window::Window::focus_window);
        return;
    }
    let Ok(window) = JournalWindow::new() else { return };
    log::info!("the journal opened in its window");
    look::dress(&window.global::<crate::Theme>());
    show_records(&window);
    window.on_dismissed(close);
    let weak = window.as_weak();
    window.on_refresh(move || weak.upgrade().iter().for_each(show_records));
    window.window().on_close_requested(|| {
        close();
        slint::CloseRequestResponse::KeepWindowShown
    });
    window.window().set_size(LogicalSize::new(WIDTH, HEIGHT));
    let _ = window.show();
    modal::after_show(&window, |window| {
        // Its height is known only now.
        window.invoke_to_end();
        // The frame is the system's: told of the app's light or dark, and given its envelope. macOS has neither to set.
        #[cfg(not(target_os = "macos"))]
        window.window().with_winit_window(|window| {
            window.set_theme(look::title_bar_theme());
            window.set_window_icon(look::window_icon());
        });
        drop(window);
    });
    OPEN.set(Some(window));
}

/// Also when the app locks or the session ends.
pub fn close() {
    let Some(window) = OPEN.take() else { return };
    let _ = window.hide();
    Timer::single_shot(Duration::ZERO, move || drop(window));
}

pub fn connect(app: &App) {
    app.on_journal_asked(open);
    app.global::<Auth>().on_journal_requested(open);
    app.global::<crate::Settings>().on_journal_asked(open);
}

#[cfg(test)]
mod tests;
