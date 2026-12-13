//! The window while nobody sees it: covered, minimised, on another desktop or taken off the screen. What is kept only to
//! draw with goes then, as it can be drawn again, and nothing of it is written to the disk. The frames of the window
//! are let go by the toolkit itself (`vendor/i-slint-backend-winit`). Only macOS says whether a window is seen.

use crate::{App, actions, memory, page_view};
use slint::{Timer, TimerMode};
use std::time::Duration;

/// How long the window is unseen first: someone going back and forth between programs has nothing drawn again.
const AFTER: Duration = Duration::from_secs(10);

thread_local! {
    static WAIT: Timer = Timer::default();
    static RESTING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn rest(app: &App) {
    RESTING.set(true);
    page_view::rest(app);
    memory::give_back();
    log::debug!("the window is not seen: what it was drawn with is let go");
}

/// The main window is seen, or no longer.
pub fn changed(unseen: bool) {
    if unseen {
        WAIT.with(|wait| {
            wait.start(TimerMode::SingleShot, AFTER, || {
                if let Some(app) = actions::main_window() {
                    rest(&app);
                }
            });
        });
        return;
    }
    WAIT.with(Timer::stop);
    if RESTING.take()
        && let Some(app) = actions::main_window()
    {
        page_view::wake(&app);
    }
}
