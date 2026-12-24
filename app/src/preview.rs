//! A look at an attachment without saving it. The file is a stranger's, so its bytes decide what is shown (`file_kind`), and it is
//! drawn only inside a web engine's sandboxed process, scripts and the network off, from a protocol
//! of its own that serves this one file. The engine lives as long as the sheet does.

use crate::webviews::{Held, Keeper, PageScriptsOff as _, Remedy, Tries};
use crate::{App, PreviewWindow, Say, actions, look, mail_view, modal};
use pm_light_core::{
    Service,
    crypto::SignatureStatus,
    file_kind::{self, Examined, Shown, Warning},
    model::{Attachment, Message},
    text::escape,
};
use slint::{Color, ComponentHandle, Timer};
use std::{
    borrow::Cow,
    cell::{Cell, RefCell},
    sync::Arc,
    time::{Duration, Instant},
};
use wry::{
    Rect,
    http::{Request, Response, StatusCode, header},
};

const WIDTH: f32 = 860.0;
const HEIGHT: f32 = 640.0;
const LOADING: i32 = 0;
const SHOWN: i32 = 1;
const NOT_SHOWN: i32 = 2;
const PROTOCOL: &str = "attachment";
const PAGE_PATH: &str = "/page";
const FILE_PATH: &str = "/file";
/// The same origin on every system, once each has written its protocol its own way.
#[cfg(not(target_os = "windows"))]
const ORIGIN: &str = "attachment://preview";
#[cfg(target_os = "windows")]
const ORIGIN: &str = "http://attachment.preview";
const POLICY: &str = "default-src 'none'; img-src 'self'; media-src 'self'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'";
/// Rounds the sheet's lower corners, which the file reaches. Only the two below it show.
const CORNER: f64 = 10.0;

thread_local! {
    static OPEN: RefCell<Option<Open>> = const { RefCell::new(None) };
    /// Numbers the sheets, so that a file arriving late cannot land in a later one.
    static TURN: Cell<u64> = const { Cell::new(0) };
    /// How often the engine ended under the sheet now, by its number.
    static TRIES: RefCell<Tries> = const { RefCell::new(Tries::new()) };
}

static KEEPER: Keeper = Keeper { what: "a preview", ended: engine_ended };

/// The webview goes before its window, or X11 ends the program: see `a_webview_is_let_go_before_its_window`.
struct Open {
    view: Option<Held>,
    window: PreviewWindow,
    file: Attachment,
    data: Option<Arc<Vec<u8>>>,
    signature: SignatureStatus,
}

/// What the protocol hands out. Nothing else exists on it.
struct Served {
    page: Vec<u8>,
    file: Arc<Vec<u8>>,
    file_type: &'static str,
}

pub fn css(color: Color) -> String {
    format!("rgb({},{},{})", color.red(), color.green(), color.blue())
}

fn page_of(content: &str, background: &str, text: &str) -> Vec<u8> {
    format!(
        r#"<!doctype html><html><head><meta charset="utf-8"><meta http-equiv="x-dns-prefetch-control" content="off"><style>html,body{{margin:0;height:100%;background:{background};color:{text}}}body{{display:grid;place-items:center}}img,video{{display:block;max-width:100%;max-height:100vh;object-fit:contain}}audio{{width:min(420px,90%)}}pre{{box-sizing:border-box;width:100%;align-self:start;margin:0;padding:4px 16px 16px;font:13px/1.5 ui-monospace,Menlo,Consolas,monospace;overflow-wrap:anywhere;white-space:pre-wrap}}::-webkit-scrollbar{{width:10px;height:0}}</style></head><body>{content}</body></html>"#
    )
    .into_bytes()
}

/// `None` for a PDF, which the engine opens itself and which has no page around it.
fn content_of(shown: &Shown, data: &[u8]) -> Option<String> {
    let file = FILE_PATH.trim_start_matches('/');
    match shown {
        Shown::Picture(_) => Some(format!(r#"<img alt="" src="{file}">"#)),
        Shown::Video(_) => Some(format!(r#"<video controls preload="metadata" src="{file}"></video>"#)),
        Shown::Audio(_) => Some(format!(r#"<audio controls preload="metadata" src="{file}"></audio>"#)),
        Shown::Text => Some(format!("<pre>{}</pre>", escape(&String::from_utf8_lossy(data)))),
        Shown::Pdf => None,
    }
}

const fn type_of(shown: &Shown) -> &'static str {
    match shown {
        Shown::Picture(mime) | Shown::Video(mime) | Shown::Audio(mime) => mime,
        Shown::Pdf => "application/pdf",
        Shown::Text => "text/plain; charset=utf-8",
    }
}

/// The part of the file asked for, inclusive at both ends. A video cannot be sought without this.
fn byte_range(wanted: Option<&str>, length: usize) -> Option<(usize, usize)> {
    let (from, to) = wanted?.strip_prefix("bytes=")?.split_once('-')?;
    let last = length.checked_sub(1)?;
    let (from, to) = match (from.trim(), to.trim()) {
        ("", tail) => (length.saturating_sub(tail.parse().ok()?), last),
        (from, "") => (from.parse().ok()?, last),
        (from, to) => (from.parse().ok()?, to.parse::<usize>().ok()?.min(last)),
    };
    (from <= to && to <= last).then_some((from, to))
}

fn plain_answer(status: StatusCode) -> Response<Cow<'static, [u8]>> {
    let mut answer = Response::new(Cow::Borrowed(&[][..]));
    *answer.status_mut() = status;
    answer
}

/// Every answer forbids guessing a type, and a page may load this file and nothing else.
fn answer(served: &Served, request: &Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
    let builder = Response::builder()
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        .header(header::CONTENT_SECURITY_POLICY, POLICY);
    let built = match request.uri().path() {
        PAGE_PATH => {
            builder.header(header::CONTENT_TYPE, "text/html; charset=utf-8").body(Cow::Owned(served.page.clone()))
        }
        FILE_PATH => {
            let builder = builder.header(header::CONTENT_TYPE, served.file_type).header(header::ACCEPT_RANGES, "bytes");
            let wanted = request.headers().get(header::RANGE).and_then(|value| value.to_str().ok());
            let length = served.file.len();
            match byte_range(wanted, length).and_then(|(from, to)| Some((from, to, served.file.get(from..=to)?))) {
                Some((from, to, part)) => builder
                    .status(StatusCode::PARTIAL_CONTENT)
                    .header(header::CONTENT_RANGE, format!("bytes {from}-{to}/{length}"))
                    .body(Cow::Owned(part.to_vec())),
                None if wanted.is_some() => {
                    builder.status(StatusCode::RANGE_NOT_SATISFIABLE).body(Cow::Borrowed(&[][..]))
                }
                None => builder.body(Cow::Owned(served.file.as_ref().clone())),
            }
        }
        _ => return plain_answer(StatusCode::NOT_FOUND),
    };
    built.unwrap_or_else(|_| plain_answer(StatusCode::INTERNAL_SERVER_ERROR))
}

/// The file's own protocol and a blank page: nothing else may load. Compared up to the end of the origin, so that
/// `http://attachment.preview.example.com` is not taken for it.
fn own_address(url: &str) -> bool {
    url == "about:blank" || url.strip_prefix(ORIGIN).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// The toolkit's lengths grow with the zoom, and the system's do not.
fn bounds(window: &PreviewWindow) -> Rect {
    let zoom = look::zoom();
    let length = |value: f32| f64::from(value) * zoom;
    crate::webviews::area(
        "a preview",
        length(window.get_page_x()),
        length(window.get_page_y()),
        length(window.get_page_width()),
        length(window.get_page_height()),
    )
}

fn draw(window: &PreviewWindow, shown: &Shown, served: Served) -> Option<Held> {
    let panel = window.global::<crate::Theme>().get_panel();
    let start = if matches!(shown, Shown::Pdf) { FILE_PATH } else { PAGE_PATH };
    let served = Arc::new(served);
    // Video and sound need the engine's media process, which mail has no use for.
    let moving = matches!(shown, Shown::Video(_) | Shown::Audio(_) | Shown::Pdf);
    let built = crate::webviews::page(&KEEPER, |builder| {
        let builder = if moving { builder } else { crate::switches::keep_to_drawing(builder) };
        builder
            .page_scripts_off()
            .with_background_color((panel.red(), panel.green(), panel.blue(), panel.alpha()))
            .with_custom_protocol(PROTOCOL.to_string(), move |_, request| answer(&served, &request))
            .with_navigation_handler(|url| own_address(&url))
            .with_url(format!("{ORIGIN}{start}"))
            .with_incognito(true)
            .with_bounds(bounds(window))
            .build_as_child(&window.window().window_handle())
    });
    match built {
        Ok(view) => {
            crate::webviews::scripts_settled(&view);
            let _ = view.zoom(look::zoom());
            mail_view::round_lower_corners(&view, CORNER);
            Some(view)
        }
        Err(error) => {
            log::error!("no webview for a preview: {}", crate::webviews::failure(&error));
            crate::actions::toast(crate::toasts::NO_ENGINE);
            None
        }
    }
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

/// The file in a webview of its own, once the sheet exists for the system, and again after the engine behind it ended.
fn show_file(window: &PreviewWindow, shown: &Shown, data: &Arc<Vec<u8>>) {
    let theme = window.global::<crate::Theme>();
    let (background, text) = (css(theme.get_panel()), css(theme.get_foreground()));
    let page = content_of(shown, data).map_or_else(Vec::new, |content| page_of(&content, &background, &text));
    let served = Served { page, file: data.clone(), file_type: type_of(shown) };
    let mut view = draw(window, shown, served);
    window.set_state(if view.is_some() { SHOWN } else { NOT_SHOWN });
    // What goes, the webview before or this one with no sheet left, goes outside the borrow: on Linux letting a
    // webview go runs GTK's loop.
    let before = OPEN.with_borrow_mut(|open| open.as_mut().map(|open| std::mem::replace(&mut open.view, view.take())));
    drop(before);
    drop(view);
}

/// The engine behind the file's page ended: the page loads again, or the file is drawn in a new webview, from the
/// bytes the sheet holds. A file that ends the engine each time is given up after a few tries, and the sheet says so
/// in plain words; it can still be saved.
fn engine_ended(remedy: Remedy) {
    let Some((window, file, data)) = OPEN.with_borrow(|open| {
        let open = open.as_ref()?;
        Some((open.window.clone_strong(), open.file.clone(), open.data.clone()?))
    }) else {
        return;
    };
    if !TRIES.with_borrow_mut(|tries| tries.again(TURN.get(), Instant::now())) {
        crate::webviews::given_up(&KEEPER);
        let gone = OPEN.with_borrow_mut(|open| open.as_mut().and_then(|open| open.view.take()));
        drop(gone);
        window.set_state(NOT_SHOWN);
        window.set_problem(window.global::<Say>().invoke_text("preview.engineStopped".into()));
        return;
    }
    if remedy == Remedy::Reload {
        OPEN.with_borrow(|open| {
            if let Some(Open { view: Some(view), .. }) = open {
                let _ = view.reload();
            }
        });
        return;
    }
    let gone = OPEN.with_borrow_mut(|open| open.as_mut().and_then(|open| open.view.take()));
    drop(gone);
    if let Some(shown) = file_kind::examine(&file.name, &file.mime, &data).shown {
        show_file(&window, &shown, &data);
    }
}

fn place() {
    OPEN.with_borrow(|open| {
        if let Some(Open { window, view: Some(view), .. }) = open {
            crate::webviews::place_at(view, bounds(window));
        }
    });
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
    let Ok(window) = PreviewWindow::new() else { return None };
    look::dress(&window.global::<crate::Theme>());
    window.set_name(file.name.as_str().into());
    window.set_state(LOADING);
    window.set_own_close(cfg!(target_os = "macos"));
    window.on_dismissed(close);
    window.on_save(save);
    window.on_moved(place);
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

#[cfg(test)]
mod tests;
