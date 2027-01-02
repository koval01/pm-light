//! Sends a prepared document to the system's print panel. It gets a webview of its own, out of sight, which goes as
//! soon as the panel closes: a mail may be plain text, or several, with no page to print. On Windows the panel is the
//! engine's and stands in the page itself, so the page has a window there (`window.rs`).

use crate::App;
use crate::webviews::{Held, Keeper, PageScriptsOff as _, Remedy, Tries};
use pm_light_core::print::{PrintDocument, PrintOptions};
use slint::{ComponentHandle, Timer};
use std::{
    cell::{Cell, RefCell},
    time::{Duration, Instant},
};
use wry::PageLoadEvent;

#[cfg(target_os = "windows")]
mod window;

const POLICY: &str = "default-src 'none'; img-src data:; style-src 'unsafe-inline'; font-src data:";
/// As in the reader: a mail's `:host` lands on an inner element, and nothing of it reaches the marks.
const FRAME_STYLE: &str = ":host{display:block;contain:content;box-sizing:border-box;padding:16px;overflow-x:auto;background:#fff;color:#000;font:14px system-ui,sans-serif;overflow-wrap:break-word}.mail{display:block}";
/// Runs in the app's own world, so it works with the page's scripts off, and each mail stays inside
/// its two shadow roots. Pictures in a mail are decoded by the time this has settled.
const PLACE: &str = "(frame=>doc=>{const root=document.createElement('div');root.id='print-root';const style=document.createElement('style');style.textContent=doc.style;root.append(style);for(const part of doc.parts){const section=document.createElement('section');section.className='print-part';section.innerHTML=part.marks;const host=document.createElement('div');section.append(host);const outer=host.attachShadow({mode:'open'});outer.innerHTML='<style>'+frame+'</style><div class=\"mail\"></div>';const inner=outer.querySelector('.mail').attachShadow({mode:'open'});inner.innerHTML='<style>'+doc.fit+'</style>'+part.head+part.html;root.append(section);}document.body.append(root);})";
const SETTLES: Duration = Duration::from_millis(150);
const CHECK_PANEL: Duration = Duration::from_millis(500);
/// Elsewhere there is no asking whether the panel is still open.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
const PANEL_MAY_TAKE: Duration = Duration::from_secs(600);

thread_local! {
    static VIEW: RefCell<Option<Held>> = const { RefCell::new(None) };
    static WATCH: Timer = Timer::default();
    /// The document, until the system's panel has it: what to start again with if the engine ends before then.
    static JOB: RefCell<Option<PrintDocument>> = const { RefCell::new(None) };
    /// Numbers the webviews made, so that what a page that went still reports cannot act on the next one.
    static MADE: Cell<u64> = const { Cell::new(0) };
    /// Numbers the printouts asked for: the engine's ends are counted for one at a time.
    static ASKED: Cell<u64> = const { Cell::new(0) };
    static TRIES: RefCell<Tries> = const { RefCell::new(Tries::new()) };
}

static KEEPER: Keeper = Keeper { what: "printing", ended: engine_ended };

pub fn page() -> String {
    format!(
        r#"<!doctype html><html><head><meta charset="utf-8"><meta http-equiv="x-dns-prefetch-control" content="off"><meta http-equiv="Content-Security-Policy" content="{POLICY}"><style>html,body{{margin:0;background:#fff}}</style></head><body></body></html>"#
    )
}

/// What the page runs to build the document. The document is JSON, which is also a script's literal.
pub fn placing(prepared: &PrintDocument) -> Option<String> {
    let document = serde_json::to_string(prepared).ok()?;
    let frame = serde_json::to_string(FRAME_STYLE).ok()?;
    Some(format!("{PLACE}({frame})({document});true"))
}

pub fn own_page(url: &str) -> bool {
    url.starts_with("about:") || url.starts_with("data:")
}

/// The webview goes, and what its page still reports is no one's.
pub fn go_away() {
    MADE.set(MADE.get() + 1);
    WATCH.with(Timer::stop);
    drop(JOB.take());
    drop(VIEW.take());
    // After its webview, as everywhere: a window takes its children along.
    #[cfg(target_os = "windows")]
    window::close();
}

/// The window of the printout has another size.
#[cfg(target_os = "windows")]
fn place_page() {
    let Some(area) = window::place() else { return };
    VIEW.with_borrow(|view| {
        if let Some(view) = view {
            crate::webviews::place_at(view, area);
        }
    });
}

#[cfg(target_os = "macos")]
fn panel_is_open(app: &App) -> bool {
    crate::modal::native_window(app.window()).is_some_and(|window| window.attachedSheet().is_some())
}

#[cfg(target_os = "macos")]
fn when_panel_closes(app: &App) {
    let weak = app.as_weak();
    WATCH.with(|timer| {
        timer.start(slint::TimerMode::Repeated, CHECK_PANEL, move || {
            if weak.upgrade().is_none_or(|app| !panel_is_open(&app)) {
                go_away();
            }
        });
    });
}

/// The person closes the window the panel stands in.
#[cfg(target_os = "windows")]
const fn when_panel_closes(_app: &App) {}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn when_panel_closes(_app: &App) {
    WATCH.with(|timer| timer.start(slint::TimerMode::SingleShot, PANEL_MAY_TAKE, go_away));
}

fn ask_system(weak: slint::Weak<App>) {
    // The panel has the document from here on, and whatever happens to the engine, it is the panel's.
    drop(JOB.take());
    VIEW.with_borrow(|view| {
        if let Some(view) = view {
            // Not before: until it has the document the page is a white sheet over the words that it is on its way.
            #[cfg(target_os = "windows")]
            let _ = view.set_visible(true);
            let _ = view.print();
        }
    });
    // The panel is put up from a later turn of the event loop.
    Timer::single_shot(CHECK_PANEL, move || {
        if let Some(app) = weak.upgrade() {
            when_panel_closes(&app);
        }
    });
}

fn place(prepared: &PrintDocument, app: &App, made: u64) {
    let Some(script) = placing(prepared) else { return };
    let weak = app.as_weak();
    VIEW.with_borrow(|view| {
        if let Some(view) = view {
            let done = view.evaluate_script_with_callback(&script, move |_| {
                let weak = weak.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    Timer::single_shot(SETTLES, move || {
                        if MADE.get() == made {
                            ask_system(weak);
                        }
                    });
                });
            });
            if done.is_err() {
                log::warn!("a document could not be placed for printing");
            }
        }
    });
}

/// Prints without a web engine where the app can, and by one elsewhere.
/// `options` are those it was prepared with: the preferences may have changed since.
pub fn print(app: &App, prepared: PrintDocument, options: &PrintOptions) {
    #[cfg(all(any(target_os = "macos", target_os = "linux"), not(feature = "proofs")))]
    crate::print_paper::print(app, prepared, options.clone());
    #[cfg(not(all(any(target_os = "macos", target_os = "linux"), not(feature = "proofs"))))]
    {
        let _ = options;
        by_engine(app, prepared);
    }
}

/// The mailbox closed: what is still being laid out is not printed, and a printout in sight goes with the mail.
pub fn forget() {
    ASKED.set(ASKED.get() + 1);
    #[cfg(target_os = "windows")]
    go_away();
}

/// The number of the printout asked for last.
#[cfg(all(any(target_os = "macos", target_os = "linux"), not(feature = "proofs")))]
pub fn asked() -> u64 {
    ASKED.get()
}

pub fn by_engine(app: &App, prepared: PrintDocument) {
    if crate::checks::refuses("the system's print panel") {
        return;
    }
    go_away();
    ASKED.set(ASKED.get() + 1);
    make(app, prepared);
}

/// The engine behind the page ended before the system's panel had the document: the printout starts again in a new
/// webview, a few times at most. After the panel has it, the panel holds what it was given, and the person is told
/// that this may not have been the whole document.
fn engine_ended(_remedy: Remedy) {
    let Some(prepared) = JOB.with_borrow(Clone::clone) else {
        if VIEW.with_borrow(Option::is_some) {
            // The panel stood in the page, and went with it.
            #[cfg(target_os = "windows")]
            go_away();
            crate::actions::toast(crate::toasts::FAILED);
        }
        return;
    };
    if !TRIES.with_borrow_mut(|tries| tries.again(ASKED.get(), Instant::now())) {
        crate::webviews::given_up(&KEEPER);
        go_away();
        crate::actions::toast(crate::toasts::FAILED);
        return;
    }
    let Some(app) = crate::actions::main_window() else { return };
    drop(VIEW.take());
    make(&app, prepared);
}

#[cfg(target_os = "windows")]
fn make(app: &App, prepared: PrintDocument) {
    let weak = app.as_weak();
    window::with(app, move |window| {
        if let Some(app) = weak.upgrade() {
            make_in(&app, prepared, &window.window().window_handle(), window::bounds(window));
        }
    });
}

#[cfg(not(target_os = "windows"))]
fn make(app: &App, prepared: PrintDocument) {
    let area = crate::webviews::area("printing", 0.0, 0.0, 1.0, 1.0);
    make_in(app, prepared, &app.window().window_handle(), area);
}

fn make_in(app: &App, prepared: PrintDocument, parent: &slint::WindowHandle, area: wry::Rect) {
    let made = MADE.get() + 1;
    MADE.set(made);
    JOB.set(Some(prepared.clone()));
    let weak = app.as_weak();
    let built = crate::webviews::page(&KEEPER, |builder| {
        crate::switches::keep_to_drawing(builder)
            .page_scripts_off()
            .with_navigation_handler(|url| own_page(&url))
            .with_on_page_load_handler(move |event, _| {
                if matches!(event, PageLoadEvent::Finished) {
                    let (weak, prepared) = (weak.clone(), prepared.clone());
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(app) = weak.upgrade().filter(|_| MADE.get() == made) {
                            place(&prepared, &app, made);
                        }
                    });
                }
            })
            .with_html(page())
            .with_incognito(true)
            .with_bounds(area)
            .with_visible(false)
            .build_as_child(parent)
    });
    match built {
        Ok(view) => {
            crate::webviews::scripts_settled(&view);
            VIEW.set(Some(view));
        }
        Err(error) => {
            log::warn!("no webview to print with: {}", crate::webviews::failure(&error));
            // The window would wait for a page that never comes.
            #[cfg(target_os = "windows")]
            {
                go_away();
                crate::actions::toast(crate::toasts::NO_ENGINE);
            }
        }
    }
}

#[cfg(test)]
mod tests;
