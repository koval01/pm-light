//! `--check-systems=<folder>`, in a debug build alone: a made-up mailbox in the real window, driven from outside by the
//! system's own pointer and keys, to see on each version of macOS and Windows what becomes of the menus, the icons, the
//! printer and everything else the app shares with its system (`.github/workflows/systems.yml`). It is for GitHub's
//! fresh machines: with no account saved and no way to Proton chosen nothing goes out. Nothing here keeps an account that
//! is saved from being signed in to, as at any start.
//!
//! The two talk through files in that folder. Outside writes a number and a word of `words.rs` into `ask`; the app takes
//! the file away, writes the number into `heard`, does what was asked, and writes the number and how it stands into
//! `state`: a system menu or a dialog holds the app until it goes, so between the two it is open.

mod words;

use crate::{App, Theme};
use slint::{
    ComponentHandle, LogicalSize, Timer, TimerMode,
    winit_030::{WinitWindowAccessor, winit::window::Window},
};
use std::{
    cell::{Cell, RefCell},
    fmt::Write as _,
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

const ARGUMENT: &str = "--check-systems=";
const LOOK: Duration = Duration::from_millis(30);
/// The smallest window the app allows: the screens of GitHub's machines are little larger.
const SIZE: LogicalSize = LogicalSize { width: 900.0, height: 580.0 };

/// Buttons of the bar over an open mail, by how far each stands from the window's right edge and its top.
const BUTTONS: [(&str, f32, f32); 3] = [("more", 120.0, 74.0), ("move", 154.0, 74.0), ("snooze", 188.0, 74.0)];

thread_local! {
    static WATCH: RefCell<Option<Timer>> = const { RefCell::new(None) };
    /// What was chosen last in a menu of the check's own, counted from one.
    static CHOSEN: Cell<usize> = const { Cell::new(0) };
    /// What the last question was answered.
    static ANSWERED: Cell<&'static str> = const { Cell::new("none") };
}

/// The folder the check talks through, when the app was started for one.
fn asked_in(arguments: impl Iterator<Item = String>) -> Option<PathBuf> {
    arguments
        .filter_map(|argument| argument.strip_prefix(ARGUMENT).map(PathBuf::from))
        .find(|path| !path.as_os_str().is_empty())
}

/// From `window_check`, once the window is up.
pub fn run_if_asked(app: &App) {
    let Some(folder) = asked_in(crate::program::arguments()) else { return };
    log::info!("a check of the system asked for");
    let weak = app.as_weak();
    let timer = Timer::default();
    timer.start(TimerMode::Repeated, LOOK, move || {
        if let (Some(app), Some((number, word))) = (weak.upgrade(), taken(&folder)) {
            answer(&app, &folder, &number, &word);
        }
    });
    WATCH.set(Some(timer));
}

/// The word that waits, with its number. Taken away at once, so that each is done once.
fn taken(folder: &Path) -> Option<(String, String)> {
    let file = folder.join("ask");
    let text = fs::read_to_string(&file).ok()?;
    fs::remove_file(&file).ok()?;
    let (number, word) = text.trim().split_once(' ')?;
    Some((number.to_string(), word.to_string()))
}

fn answer(app: &App, folder: &Path, number: &str, word: &str) {
    write_whole(folder, "heard", number);
    let known = words::run(app, word);
    log::info!("the system check: word {number} {}", if known { "done" } else { "not known" });
    write_whole(folder, "state", &format!("number={number}\nknown={known}\n{}", state(app)));
}

/// Under another name first: the other side never reads half of it. Windows refuses the name while that side has the file
/// open, which is over in a moment.
fn write_whole(folder: &Path, name: &str, text: &str) {
    let coming = folder.join(format!("{name}.part"));
    let written = fs::write(&coming, text).is_ok()
        && (0..50).any(|_| {
            let named = fs::rename(&coming, folder.join(name)).is_ok();
            if !named {
                std::thread::sleep(Duration::from_millis(10));
            }
            named
        });
    if !written {
        log::warn!("the system check could not answer");
    }
}

/// How the app stands, a line for each thing: places are the screen's own pixels on Windows and points on macOS, as the
/// pointer is moved on each.
fn state(app: &App) -> String {
    let window = app.window();
    let scale = window.scale_factor();
    let seen = |ask: fn(&Window) -> Option<bool>| window.with_winit_window(ask).flatten().unwrap_or(false);
    let size = window.size().to_logical(scale);
    let mut text = String::new();
    for (name, value) in [
        ("visible", window.is_visible()),
        ("minimised", window.is_minimized()),
        ("maximised", window.is_maximized()),
        ("full_screen", window.is_fullscreen()),
        ("in_front", seen(|window| Some(window.has_focus()))),
        ("dark", app.global::<Theme>().get_dark()),
        ("starts_with_system", crate::startup::enabled()),
    ] {
        let _ = writeln!(text, "{name}={value}");
    }
    let _ = writeln!(text, "scale={scale}\nwidth={}\nheight={}", size.width, size.height);
    let _ = writeln!(text, "chosen={}\nanswered={}", CHOSEN.get(), ANSWERED.get());
    let corner = window.with_winit_window(|window| window.inner_position().ok()).flatten();
    if let Some(corner) = corner {
        let corner = corner.to_logical::<f32>(f64::from(scale));
        let unit = if cfg!(target_os = "macos") { 1.0 } else { scale };
        for (name, x, y) in places(size) {
            let _ = writeln!(text, "{name}={:.0} {:.0}", (corner.x + x) * unit, (corner.y + y) * unit);
        }
    }
    text
}

/// Where the buttons and the middle of the mail stand in a window of this size.
fn places(size: LogicalSize) -> Vec<(&'static str, f32, f32)> {
    let mut places: Vec<_> = BUTTONS.iter().map(|(name, right, top)| (*name, size.width - right, *top)).collect();
    places.push(("mail", size.width - 250.0, size.height / 2.0));
    places
}

#[cfg(test)]
mod tests;
