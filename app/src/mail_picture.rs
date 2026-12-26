//! A picture of the open mail, whole: its sender, subject and date over its body, laid out as for printing and drawn
//! by Blitz (`blitz.rs`), or by a webview out of sight (`engine.rs`) when the preferences choose the system's engine or
//! Blitz does not take the mail. It goes to the clipboard, to paste into a chat, or to the system's menu for sharing. A
//! picture leaves Proton's encryption, and the person is told so once, before the first.
//!
//! Pictures from the sender's server are in it only when they are shown in the reader.

use crate::{App, actions, page_view, preferences, print_dialog, settings::say, toasts};
use pm_light_core::{
    PrintScope, Service,
    print::{PrintDocument, PrintOptions},
};
use slint::ComponentHandle;
use std::{cell::Cell, path::PathBuf, sync::Arc};

mod blitz;
pub mod check;
mod engine;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
use macos as system;
#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
use windows as system;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use linux as system;
mod pixels;

/// About the width of a phone held sideways: a chat shows the picture without shrinking its text much.
pub const WIDTH: f64 = 720.0;
/// Taller than this, in points, the picture is cut: no chat shows it readably, and its pixels would run to hundreds of
/// megabytes.
pub const TALLEST: f64 = 16_000.0;
/// Pixels to a point, for sharp text on any screen it is looked at. WebKitGTK draws at the screen's own.
pub const SCALE: f64 = 2.0;
/// Pixels a picture may have, about 100 MB while it is made: a tall mail is drawn less fine than `SCALE`.
const MOST_PIXELS: f64 = 25_000_000.0;
/// Paper's margins, where the holes and folds go, are not wanted round a picture: a chat adds its own.
const PICTURE_STYLE: &str = ".print-part{padding:20px 24px}";
/// The name a shared picture has. Nothing of the mail is in it: the file may be seen by the app it goes to.
const SHARED_NAME: &str = "mail.png";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    Copy,
    Share,
    /// The made-up mail of `check`, for CI.
    Check,
    /// A real mail of the account check: only its size is kept.
    Account,
}

/// A drawn mail, as PNG.
pub struct Picture {
    pub png: Vec<u8>,
    /// The mail went on past `TALLEST`.
    pub cut: bool,
}

thread_local! {
    /// How far the picture has come, for the journal and for a check that stops on the way.
    static STAGE: Cell<&'static str> = const { Cell::new("not begun") };
    /// Numbers the pictures asked for: what comes of an earlier one is let go, and the engine's ends are counted for one.
    static ASKED: Cell<u64> = const { Cell::new(0) };
}

/// The stage the picture has reached, to the journal.
fn reached(stage: &'static str) {
    STAGE.set(stage);
    log::debug!("the mail picture: {stage}");
}

/// The last stage the picture reached.
#[must_use]
pub fn stage() -> &'static str {
    STAGE.get()
}

/// Whether this system can hand a picture to its menu for sharing.
#[must_use]
pub const fn can_share() -> bool {
    system::CAN_SHARE
}

/// Pixels to a point for a page of this size: `SCALE`, or less for a tall one, never under one.
#[must_use]
pub fn scale_for(width: f64, height: f64) -> f64 {
    let area = width * height;
    if !area.is_finite() || area <= 0.0 {
        return SCALE;
    }
    (MOST_PIXELS / area).sqrt().clamp(1.0, SCALE)
}

/// What printing lays out, without anything that is only for paper.
#[must_use]
pub fn options(images: bool) -> PrintOptions {
    PrintOptions {
        headers: true,
        images,
        technical: false,
        history: false,
        new_sheet_each: false,
        #[cfg(feature = "proofs")]
        check_code: false,
        #[cfg(feature = "proofs")]
        seal: false,
        hole_mark: false,
        ..PrintOptions::default()
    }
}

/// A real mail drawn for the account check, which keeps nothing of it but its size.
pub fn draw_for_check(app: &App, prepared: PrintDocument) {
    draw(app, for_a_picture(prepared), Purpose::Account);
}

fn folder() -> Option<PathBuf> {
    // Inside the cache folder that quitting empties.
    Some(dirs::cache_dir()?.join(crate::guard::IDENTIFIER).join("shared"))
}

pub fn go_away() {
    ASKED.set(ASKED.get() + 1);
    engine::go_away();
}

/// Told once: the picture is the mail, readable by whoever gets it.
fn warned(app: &App) -> bool {
    if preferences::get().picture_warned {
        return true;
    }
    let agreed = actions::confirmed(
        &say(app, "picture.warnTitle"),
        &say(app, "picture.warnText"),
        &say(app, "picture.continue"),
        &say(app, "common.cancel"),
    );
    if agreed {
        preferences::change(|preferences| preferences.picture_warned = true);
    }
    agreed
}

/// The open mail as a picture, for `purpose`.
pub fn take(service: &Arc<Service>, app: &App, purpose: Purpose) {
    if purpose == Purpose::Share && !can_share() {
        return;
    }
    // The mail on screen, which in a conversation is not always the one its row opens.
    let Some(open) = crate::view::open_message_id() else { return };
    if !warned(app) {
        return;
    }
    let (labels, options) = (print_dialog::labels(app), options(!app.get_images_held()));
    let (service, weak) = (service.clone(), app.as_weak());
    log::info!("a picture of a mail asked for, to {}", if purpose == Purpose::Share { "share" } else { "copy" });
    tokio::spawn(async move {
        let prepared = service.print_document(PrintScope::Message(open), &options, &labels).await;
        let _ = weak.upgrade_in_event_loop(move |app| match prepared {
            Ok(prepared) if !prepared.parts.is_empty() => draw(&app, for_a_picture(prepared), purpose),
            Ok(_) => {}
            Err(error) => {
                log::warn!("no picture of a mail: {}", error.kind());
                actions::toast(toasts::FAILED);
            }
        });
    });
}

/// The printed layout with a picture's margins.
#[must_use]
pub fn for_a_picture(mut prepared: PrintDocument) -> PrintDocument {
    prepared.style.push_str(PICTURE_STYLE);
    prepared
}

fn failed(what: &str) {
    log::warn!("no picture of a mail: {what}");
    check::failed();
    crate::account_check::failed("drawing the mail");
    go_away();
    actions::toast(toasts::FAILED);
}

/// By Blitz when it draws the reader's mail, and by the system's engine otherwise or when Blitz has none. The check's own
/// mail always goes to the engine: it is what the check is of, and it asks for Blitz's drawing by itself.
fn draw(app: &App, prepared: PrintDocument, purpose: Purpose) {
    go_away();
    if purpose == Purpose::Check || !page_view::chosen() {
        return engine::make(app, prepared, purpose);
    }
    let (asked, weak, spare) = (ASKED.get(), app.as_weak(), prepared.clone());
    reached("drawing by Blitz");
    let begun = blitz::draw(prepared, move |drawn| {
        if ASKED.get() != asked {
            return;
        }
        if let Some(picture) = drawn {
            reached("drawn");
            deliver(&picture, purpose);
        } else if let Some(app) = weak.upgrade() {
            log::info!("the mail picture goes to the system's engine");
            engine::make(&app, spare, purpose);
        }
    });
    if !begun {
        failed("no thread");
    }
}

fn deliver(picture: &Picture, purpose: Purpose) {
    log::info!("a picture of a mail drawn: {} KB{}", picture.png.len() / 1024, if picture.cut { ", cut" } else { "" });
    match purpose {
        Purpose::Check => check::finish(&picture.png, picture.cut),
        Purpose::Account => {
            let size = image::ImageReader::new(std::io::Cursor::new(&picture.png)).with_guessed_format().ok();
            let (width, height) = size.and_then(|reader| reader.into_dimensions().ok()).unwrap_or((0, 0));
            crate::account_check::finish(&picture.png, width, height);
        }
        Purpose::Copy => {
            if system::copy(&picture.png) {
                actions::toast(if picture.cut { toasts::PICTURE_CUT } else { toasts::PICTURE_COPIED });
            } else {
                failed("not copied");
            }
        }
        Purpose::Share => {
            let Some(path) = folder().map(|folder| folder.join(SHARED_NAME)) else { return failed("no folder") };
            let written = path.parent().is_some_and(|folder| std::fs::create_dir_all(folder).is_ok())
                && std::fs::write(&path, &picture.png).is_ok();
            let Some(app) = actions::main_window() else { return };
            if !written || !system::share(&app, &path) {
                failed("not shared");
            } else if picture.cut {
                actions::toast(toasts::PICTURE_CUT);
            }
        }
    }
}

#[cfg(test)]
mod tests;
