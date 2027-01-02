//! `--check-window`: the window goes through the ways a person keeps it, on a fixed timetable, for CI to photograph:
//! as it opened, maximised, full screen, and back. CI starts the app so and takes a picture of the screen at the
//! middle of each step (`.github/workflows/build.yml`).

#[cfg(debug_assertions)]
mod system_check;

use crate::App;
use slint::{ComponentHandle, Timer};
use std::time::Duration;

const ARGUMENT: &str = "--check-window";

/// Each step, from the start of the check: CI photographs at the middle of each.
pub const STEPS: [(Duration, &str); 3] = [
    (Duration::from_secs(10), "maximised"),
    (Duration::from_secs(15), "full screen"),
    (Duration::from_secs(20), "as it opened"),
];

#[must_use]
pub fn asked_in(mut arguments: impl Iterator<Item = String>) -> bool {
    arguments.any(|argument| argument == ARGUMENT)
}

/// From `main`, once the window is up.
pub fn run_if_asked(app: &App) {
    #[cfg(debug_assertions)]
    system_check::run_if_asked(app);
    if !asked_in(crate::program::arguments()) {
        return;
    }
    log::info!("a check of the window's ways asked for");
    for (at, step) in STEPS {
        let weak = app.as_weak();
        Timer::single_shot(at, move || {
            let Some(app) = weak.upgrade() else { return };
            let window = app.window();
            match step {
                "maximised" => window.set_maximized(true),
                "full screen" => window.set_fullscreen(true),
                _ => {
                    window.set_fullscreen(false);
                    window.set_maximized(false);
                }
            }
            log::info!("the window: {step}");
        });
    }
    // On Linux a menu from the window is a small window of our own (`popup.rs`), unlike the blocking system menus on
    // macOS and Windows: open one for CI to photograph and close it again before the check ends.
    #[cfg(target_os = "linux")]
    {
        let weak = app.as_weak();
        Timer::single_shot(Duration::from_secs(23), move || {
            if let Some(app) = weak.upgrade() {
                crate::tray::show_more(&app);
            }
        });
        Timer::single_shot(Duration::from_secs(27), crate::popup::close);
        // Before the menu, which is the next window: an error left to winit ends the app as it opens one.
        Timer::single_shot(Duration::from_secs(22), || {
            log::info!("X11 is asked for what it refuses: {}", a_refused_call().is_some());
        });
    }
}

/// A call on GTK's connection to X11 that is refused, as the web engine's drivers make them: for a window that another
/// connection has taken away by then.
#[cfg(target_os = "linux")]
fn a_refused_call() -> Option<()> {
    use gtk::{gdk, prelude::*};
    let ours = gdk::Display::default()?;
    let other = gdk::Display::open(&ours.name())?;
    let attributes = gdk::WindowAttr { window_type: gdk::WindowType::Temp, width: 1, height: 1, ..Default::default() };
    let window = gdk::Window::new(Some(&other.default_screen().root_window()?), &attributes);
    other.sync();
    let number = window.downcast_ref::<gdkx11::X11Window>()?.xid();
    let seen = gdkx11::X11Window::foreign_new_for_display(ours.downcast_ref()?, number);
    window.destroy();
    other.sync();
    seen.upcast_ref::<gdk::Window>().raise();
    ours.sync();
    other.close();
    Some(())
}

#[cfg(test)]
mod tests;
