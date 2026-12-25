//! `--check-picture=<file>`: once the window is up, a made-up mail is drawn as a picture the way a real one is, written
//! to that file, and put on a clipboard. CI starts the app so on every system, with no account signed in, and keeps
//! the picture: it is the one look a system without a person at it gets at its web engine drawing mail.
//!
//! On macOS the clipboard is one of its own, never the person's; elsewhere it is the system's, so the flag is for CI.
//! Beside the picture, `<file>.txt` says what came of it, in numbers and words of this file only.
//!
//! Then the same mail is drawn once more, and once its page has loaded, the engine's page processes are ended, as a
//! person might in Task Manager: the picture must come back by itself. The note says so with `revived=true`. On Linux
//! it also says whether the processes were in WebKitGTK's sandbox, with `confined=`, and how many of the engine's
//! processes are left once its last page is gone, with `engine_left=`: none, or their memory is held for nothing.
//!
//! Last, Blitz draws the mail, as it does for most people: into `<file>.blitz.png`, its size in the note as
//! `blitz_width=` and `blitz_height=`, or `blitz=failed`.

use super::{Picture, Purpose, blitz, draw, for_a_picture, options, stage, system};
use crate::{App, modal, print_dialog};
use pm_light_core::print::{PrintDocument, sample_document};
use std::{
    cell::{Cell, RefCell},
    io::{Cursor, Write as _},
    path::PathBuf,
};

mod ending;

const ARGUMENT: &str = "--check-picture=";
/// Far longer than a picture takes: past it the check reports the stage it stopped at.
const PATIENCE: std::time::Duration = std::time::Duration::from_secs(20);
/// The engine's processes are given this long to end once its last page is gone.
#[cfg(target_os = "linux")]
const ENGINE_ENDS: std::time::Duration = std::time::Duration::from_secs(5);

thread_local! {
    static WRITE_TO: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
    static ROUND: Cell<Round> = const { Cell::new(Round::First) };
}

/// Which drawing of the check this is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Round {
    First,
    /// Drawn again: the engine's processes are to be ended once the page has loaded.
    EndAtLoad,
    /// They were, this many: the picture has to come back by itself.
    Ended(usize),
}

/// The file the check writes to, when the app was started for one.
#[must_use]
pub fn asked_in(arguments: impl Iterator<Item = String>) -> Option<PathBuf> {
    arguments
        .filter_map(|argument| argument.strip_prefix(ARGUMENT).map(PathBuf::from))
        .find(|path| !path.as_os_str().is_empty())
}

/// From `main`, once the window is up.
pub fn run_if_asked(app: &App) {
    let Some(path) = asked_in(crate::program::arguments()) else { return };
    log::info!("a check of the mail picture asked for");
    WRITE_TO.set(Some(path));
    ROUND.set(Round::First);
    modal::after_show(app, |app| {
        draw_sample(&app);
        slint::Timer::single_shot(PATIENCE, || {
            if ROUND.get() == Round::First
                && let Some(path) = WRITE_TO.take()
            {
                log::warn!("the mail picture stopped at: {}", stage());
                let _ = std::fs::write(note_of(path), format!("failed\nstopped at: {}\n", stage()));
            }
        });
    });
}

fn sample(app: &App) -> PrintDocument {
    for_a_picture(sample_document(&options(true), &print_dialog::labels(app)))
}

fn draw_sample(app: &App) {
    draw(app, sample(app), Purpose::Check);
}

/// The path with `more` at its end.
fn beside(path: PathBuf, more: &str) -> PathBuf {
    let mut name = path.into_os_string();
    name.push(more);
    PathBuf::from(name)
}

fn note_of(path: PathBuf) -> PathBuf {
    beside(path, ".txt")
}

/// The third round: the same mail by Blitz.
fn draw_by_blitz(path: PathBuf) {
    let Some(app) = crate::actions::main_window() else { return };
    let note = path.clone();
    let begun = blitz::draw(sample(&app), move |drawn| {
        let written = drawn
            .as_ref()
            .is_some_and(|picture| std::fs::write(beside(path.clone(), ".blitz.png"), &picture.png).is_ok());
        log::info!("the check's mail drawn by Blitz: {written}");
        add_to_note(path, &by_blitz(drawn.as_ref().filter(|_| written)));
    });
    if !begun {
        add_to_note(note, &by_blitz(None));
    }
}

/// What the note adds of Blitz's picture.
#[must_use]
fn by_blitz(drawn: Option<&Picture>) -> String {
    drawn.map_or_else(
        || "blitz=failed\n".to_string(),
        |picture| {
            let (width, height) = size_of(&picture.png);
            format!("blitz_width={width}\nblitz_height={height}\n")
        },
    )
}

fn size_of(png: &[u8]) -> (u32, u32) {
    let reader = image::ImageReader::new(Cursor::new(png)).with_guessed_format().ok();
    reader.and_then(|reader| reader.into_dimensions().ok()).unwrap_or((0, 0))
}

/// Adds lines to the note, after what the first picture wrote.
fn add_to_note(path: PathBuf, lines: &str) {
    let note = std::fs::OpenOptions::new().append(true).open(note_of(path));
    let written = note.and_then(|mut note| note.write_all(lines.as_bytes()));
    if let Err(error) = written {
        log::warn!("the note of the picture check was not added to: {:?}", error.kind());
    }
}

/// The second round: the same mail, with the engine's processes ended on the way.
fn draw_again() {
    let Some(app) = crate::actions::main_window() else { return };
    log::info!("the mail picture is drawn again, and its engine ended on the way");
    ROUND.set(Round::EndAtLoad);
    draw_sample(&app);
    slint::Timer::single_shot(PATIENCE, || {
        if ROUND.get() != Round::First
            && let Some(path) = WRITE_TO.take()
        {
            log::warn!("the mail picture did not come back, stopped at: {}", stage());
            add_to_note(path, &format!("revived=false\nrevival stopped at: {}\n", stage()));
        }
    });
}

/// The check's page has loaded. In the second round, this is when its engine is ended.
pub fn page_loaded() {
    if ROUND.get() != Round::EndAtLoad {
        return;
    }
    #[cfg(target_os = "linux")]
    if let Some(path) = WRITE_TO.with_borrow(Clone::clone) {
        add_to_note(path, &format!("confined={}\n", crate::webviews::confined::pages_are_apart()));
    }
    let ended = ending::end_page_processes();
    log::info!("the picture check ended {ended} of the engine's page processes");
    ROUND.set(Round::Ended(ended));
    if ended == 0
        && let Some(path) = WRITE_TO.take()
    {
        add_to_note(path, "revived=false\nno page process of the engine was found to end\n");
    }
}

/// What `<file>.txt` holds.
#[must_use]
pub fn report(png: &[u8], cut: bool, copied: bool) -> String {
    let (width, height) = size_of(png);
    format!("width={width}\nheight={height}\nbytes={}\ncut={cut}\ncopied={copied}\n", png.len())
}

/// The picture is drawn: to the file, and onto a clipboard. In the second round, the note says it came back.
pub fn finish(png: &[u8], cut: bool) {
    if let Round::Ended(ended) = ROUND.get() {
        let Some(path) = WRITE_TO.take() else { return };
        log::info!("the mail picture came back after its engine was ended: {} KB", png.len() / 1024);
        add_to_note(path.clone(), &revived(png, ended));
        draw_by_blitz(path.clone());
        #[cfg(target_os = "linux")]
        slint::Timer::single_shot(ENGINE_ENDS, move || {
            // The program itself is counted too.
            let left = crate::memory::counted_processes().len().saturating_sub(1);
            log::info!("the mail picture is gone, and {left} processes of its engine are left");
            add_to_note(path, &format!("engine_left={left}\n"));
        });
        #[cfg(not(target_os = "linux"))]
        drop(path);
        return;
    }
    let Some(path) = WRITE_TO.with_borrow(Clone::clone) else { return };
    let copied = system::copy_checked(png);
    let written = std::fs::write(&path, png).is_ok() && std::fs::write(note_of(path), report(png, cut, copied)).is_ok();
    log::info!("the mail picture checked: {} KB, copied {copied}, written {written}", png.len() / 1024);
    // On a later turn: the first picture's webview is still going.
    slint::Timer::single_shot(std::time::Duration::ZERO, draw_again);
}

/// What the note adds once the picture came back.
#[must_use]
pub fn revived(png: &[u8], ended: usize) -> String {
    let (width, _) = size_of(png);
    format!("revived=true\nrevived_width={width}\nprocesses_ended={ended}\n")
}

/// The check could not draw: the note says so, and no picture is left to be taken for one.
pub fn failed() {
    let Some(path) = WRITE_TO.take() else { return };
    if ROUND.get() == Round::First {
        let _ = std::fs::write(note_of(path), "failed\n");
    } else {
        add_to_note(path, &format!("revived=false\nrevival failed at: {}\n", stage()));
    }
}

#[cfg(test)]
mod tests;
