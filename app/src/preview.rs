//! A look at an attachment without saving it. The file is a stranger's, so its bytes decide what is shown (`file_kind`).
//! Pictures and text are drawn in the window itself, by `picture.rs` and `text.rs`; what is left, a PDF, a video, a
//! sound and an SVG, by a web engine (`engine.rs`).

use crate::{App, PreviewWindow, Say, actions, look, modal, webviews::Held};
use pm_light_core::{
    Service,
    crypto::SignatureStatus,
    file_kind::{self, Examined, Shown, Warning},
    model::{Attachment, Message},
};
use slint::{Color, ComponentHandle, Timer};
use std::{
    cell::{Cell, RefCell},
    sync::Arc,
    time::Duration,
};

mod engine;
mod picture;
mod text;

const WIDTH: f32 = 860.0;
const HEIGHT: f32 = 640.0;
const LOADING: i32 = 0;
const SHOWN: i32 = 1;
const NOT_SHOWN: i32 = 2;
/// A program of a kind, with filters and pictures in pictures: only an engine in a process of its own draws it.
const SVG: &str = "image/svg+xml";

thread_local! {
    static OPEN: RefCell<Option<Open>> = const { RefCell::new(None) };
    /// Numbers the sheets, so that a file arriving late cannot land in a later one.
    static TURN: Cell<u64> = const { Cell::new(0) };
}

/// The webview goes before its window, or X11 ends the program: see `a_webview_is_let_go_before_its_window`.
struct Open {
    view: Option<Held>,
    window: PreviewWindow,
    file: Attachment,
    data: Option<Arc<Vec<u8>>>,
    signature: SignatureStatus,
}

pub fn css(color: Color) -> String {
    format!("rgb({},{},{})", color.red(), color.green(), color.blue())
}

fn warning_text(window: &PreviewWindow, examined: &Examined, signature: SignatureStatus) -> String {
    let key = match examined.warning {
        // Said before all else: whatever the file is, it is not what its sender signed.
        _ if signature == SignatureStatus::Invalid => "preview.changed",
        Some(Warning::Program) => "preview.program",
        Some(Warning::NotWhatItClaims) => "preview.notWhatItClaims",
        None if examined.shown.is_none() => "preview.cannotShow",
        None => return String::new(),
    };
    window.global::<Say>().invoke_text(key.into()).to_string()
}

fn arrived(turn: u64, file_come: Option<(Vec<u8>, SignatureStatus)>) {
    if turn != TURN.get() {
        return;
    }
    let Some((window, file)) =
        OPEN.with_borrow(|open| open.as_ref().map(|open| (open.window.clone_strong(), open.file.clone())))
    else {
        return;
    };
    let Some((data, signature)) = file_come.map(|(data, signature)| (Arc::new(data), signature)) else {
        log::warn!("a file for a preview did not arrive");
        window.set_state(NOT_SHOWN);
        window.set_problem(window.global::<Say>().invoke_text("reader.previewFailed".into()));
        return;
    };
    let examined = file_kind::examine(&file.name, &file.mime, &data);
    // The type found in the bytes and a size: never the file's name.
    log::info!("a preview of {} KB: shown as {:?}, warning {:?}", data.len() / 1024, examined.shown, examined.warning);
    window.set_problem(warning_text(&window, &examined, signature).into());
    window.set_arrived(true);
    OPEN.with_borrow_mut(|open| {
        if let Some(open) = open {
            open.data = Some(data.clone());
            open.signature = signature;
        }
    });
    let Some(shown) = examined.shown else {
        window.set_state(NOT_SHOWN);
        return;
    };
    modal::after_show(&window, move |window| show_file(&window, &shown, &data));
}

/// The file, once the sheet exists for the system: pictures and text in the window itself, and what only an engine draws
/// in a webview.
fn show_file(window: &PreviewWindow, shown: &Shown, data: &Arc<Vec<u8>>) {
    match shown {
        Shown::Text => text::show(window, data),
        Shown::Picture(mime) if *mime != SVG => picture::show(window, mime, data),
        _ => engine::show(window, shown, data),
    }
}

/// The sheet has another size.
fn resized() {
    engine::place();
    picture::resized();
}

fn save() {
    let Some((file, data, signature)) = OPEN.with_borrow(|open| {
        let open = open.as_ref()?;
        Some((open.file.clone(), open.data.clone()?, open.signature))
    }) else {
        return;
    };
    close();
    if let Some(app) = actions::main_window() {
        actions::write_out(&app, &file, &data, signature);
    }
}

pub fn close() {
    let Some(mut open) = OPEN.take() else { return };
    drop(open.view.take());
    if let Some(app) = actions::main_window() {
        modal::dismiss(app.window(), open.window.window());
    }
    let _ = open.window.hide();
    Timer::single_shot(Duration::ZERO, move || drop(open));
}

pub fn open(service: &Arc<Service>, app: &App, message: &Message, file: Attachment) {
    let Some(turn) = open_window(app, &file) else { return };
    let (service, message) = (service.clone(), message.clone());
    tokio::spawn(async move {
        let data = service.checked_attachment(&message, &file).await.ok();
        let _ = slint::invoke_from_event_loop(move || arrived(turn, data));
    });
}

/// A text of the app's own, such as its license, in the same viewer as an attachment.
pub fn show_text(app: &App, name: &str, text: Vec<u8>) {
    let file = Attachment {
        id: String::new(),
        name: name.to_string(),
        size: u64::try_from(text.len()).unwrap_or(u64::MAX),
        mime: "text/plain".to_string(),
        key_packets: String::new(),
        signed: false,
        signature: None,
        inline: false,
        content_id: None,
        previewable: true,
    };
    if let Some(turn) = open_window(app, &file) {
        arrived(turn, Some((text, SignatureStatus::Unsigned)));
    }
}

/// The viewer, waiting for its file. `None` when one is open already.
fn open_window(app: &App, file: &Attachment) -> Option<u64> {
    if OPEN.with_borrow(Option::is_some) {
        return None;
    }
    let Ok(window) = modal::over(app.window(), PreviewWindow::new) else { return None };
    look::dress(&window.global::<crate::Theme>());
    window.set_name(file.name.as_str().into());
    window.set_state(LOADING);
    window.set_own_close(cfg!(target_os = "macos"));
    window.on_dismissed(close);
    window.on_save(save);
    window.on_moved(resized);
    window.window().on_close_requested(|| {
        close();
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
    OPEN.set(Some(Open { view: None, window, file: file.clone(), data: None, signature: SignatureStatus::Unknown }));
    TURN.set(TURN.get() + 1);
    Some(TURN.get())
}
