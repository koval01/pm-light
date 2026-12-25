//! What only a web engine draws of a file: a PDF, a video, a sound, an SVG. It does so in its own sandboxed process,
//! scripts and the network off, from a protocol of its own that serves this one file. The engine lives as long as the
//! sheet does.

use super::{NOT_SHOWN, OPEN, Open, SHOWN, TURN, css};
use crate::webviews::{Held, Keeper, PageScriptsOff as _, Remedy, Tries};
use crate::{PreviewWindow, Say, look, mail_view};
use pm_light_core::file_kind::{self, Shown};
use slint::ComponentHandle;
use std::{borrow::Cow, cell::RefCell, sync::Arc, time::Instant};
use wry::{
    Rect,
    http::{Request, Response, StatusCode, header},
};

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
    /// How often the engine ended under the sheet now, by its number.
    static TRIES: RefCell<Tries> = const { RefCell::new(Tries::new()) };
}

static KEEPER: Keeper = Keeper { what: "a preview", ended: engine_ended };

/// What the protocol hands out. Nothing else exists on it.
struct Served {
    page: Vec<u8>,
    file: Arc<Vec<u8>>,
    file_type: &'static str,
}

fn page_of(content: &str, background: &str, text: &str) -> Vec<u8> {
    format!(
        r#"<!doctype html><html><head><meta charset="utf-8"><meta http-equiv="x-dns-prefetch-control" content="off"><style>html,body{{margin:0;height:100%;background:{background};color:{text}}}body{{display:grid;place-items:center}}img,video{{display:block;max-width:100%;max-height:100vh;object-fit:contain}}audio{{width:min(420px,90%)}}::-webkit-scrollbar{{width:10px;height:0}}</style></head><body>{content}</body></html>"#
    )
    .into_bytes()
}

/// `None` for a PDF, which the engine opens itself and which has no page around it, and for text, which is no engine's.
fn content_of(shown: &Shown) -> Option<String> {
    let file = FILE_PATH.trim_start_matches('/');
    match shown {
        Shown::Picture(_) => Some(format!(r#"<img alt="" src="{file}">"#)),
        Shown::Video(_) => Some(format!(r#"<video controls preload="metadata" src="{file}"></video>"#)),
        Shown::Audio(_) => Some(format!(r#"<audio controls preload="metadata" src="{file}"></audio>"#)),
        Shown::Pdf | Shown::Text => None,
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

/// The file in a webview of its own, once the sheet exists for the system, and again after the engine behind it ended.
pub fn show(window: &PreviewWindow, shown: &Shown, data: &Arc<Vec<u8>>) {
    let theme = window.global::<crate::Theme>();
    let (background, text) = (css(theme.get_panel()), css(theme.get_foreground()));
    let page = content_of(shown).map_or_else(Vec::new, |content| page_of(&content, &background, &text));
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
        show(&window, &shown, &data);
    }
}

/// The page goes where the sheet has it.
pub fn place() {
    OPEN.with_borrow(|open| {
        if let Some(Open { window, view: Some(view), .. }) = open {
            crate::webviews::place_at(view, bounds(window));
        }
    });
}

#[cfg(test)]
mod tests;
