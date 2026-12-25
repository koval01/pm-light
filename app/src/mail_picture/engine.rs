//! The mail's picture drawn by the system's web engine, in a webview out of sight that lives until the picture is there.

use super::{ASKED, Picture, Purpose, TALLEST, WIDTH, check, deliver, failed, reached, system};
use crate::webviews::{Held, Keeper, PageScriptsOff as _, Remedy, Tries};
use crate::{App, actions, print_view};
use pm_light_core::print::PrintDocument;
use slint::{ComponentHandle, Timer};
use std::{
    cell::{Cell, RefCell},
    time::{Duration, Instant},
};
use wry::{PageLoadEvent, Rect, dpi::LogicalPosition};

/// For the pictures in the mail to be decoded once the page has its size.
const SETTLES: Duration = Duration::from_millis(250);
const MEASURE: &str = "Math.ceil(document.documentElement.scrollHeight)";

thread_local! {
    static VIEW: RefCell<Option<Held>> = const { RefCell::new(None) };
    /// What the picture is drawn from and for, until it is delivered: what to start again with if the engine ends.
    static JOB: RefCell<Option<(PrintDocument, Purpose)>> = const { RefCell::new(None) };
    /// Numbers the webviews made, so that what a page that went still reports cannot act on the next one.
    static MADE: Cell<u64> = const { Cell::new(0) };
    static TRIES: RefCell<Tries> = const { RefCell::new(Tries::new()) };
}

static KEEPER: Keeper = Keeper { what: "the mail picture", ended: engine_ended };

pub fn go_away() {
    drop(JOB.take());
    drop(VIEW.take());
}

/// The height the page is drawn at, from what it measured, and whether that cuts it. Nonsense is one line.
#[must_use]
pub fn drawn_height(measured: &str) -> (f64, bool) {
    let height =
        measured.trim().trim_matches('"').parse::<f64>().ok().filter(|height| height.is_finite() && *height >= 1.0);
    height.map_or((1.0, false), |height| (height.min(TALLEST), height > TALLEST))
}

/// Where the page is drawn. An engine that draws a hidden page gets it at the window's corner, hidden; one that does
/// not gets it shown, past the window's left edge, where the window clips it away.
fn out_of_sight() -> LogicalPosition<f64> {
    if system::DRAWS_HIDDEN { LogicalPosition::new(0.0, 0.0) } else { LogicalPosition::new(-(WIDTH + 64.0), 0.0) }
}

/// The page's place, `height` tall, where no one sees it.
fn area(height: f64) -> Rect {
    let at = out_of_sight();
    crate::webviews::area("the mail picture", at.x, at.y, WIDTH, height)
}

/// The engine behind the page ended before the picture was delivered: it is drawn again from the start in a new
/// webview, a few times at most, and then fails as any picture that could not be drawn.
fn engine_ended(_remedy: Remedy) {
    let Some((prepared, purpose)) = JOB.with_borrow(Clone::clone) else { return };
    if !TRIES.with_borrow_mut(|tries| tries.again(ASKED.get(), Instant::now())) {
        crate::webviews::given_up(&KEEPER);
        failed("the engine ended");
        return;
    }
    let Some(app) = actions::main_window() else { return };
    drop(VIEW.take());
    reached("drawn again");
    make(&app, prepared, purpose);
}

pub fn make(app: &App, prepared: PrintDocument, purpose: Purpose) {
    let made = MADE.get() + 1;
    MADE.set(made);
    JOB.set(Some((prepared.clone(), purpose)));
    reached("making the page");
    let weak = app.as_weak();
    let built = crate::webviews::page(&KEEPER, |builder| {
        crate::switches::keep_to_drawing(builder)
            .page_scripts_off()
            .with_navigation_handler(|url| print_view::own_page(&url))
            .with_on_page_load_handler(move |event, _| {
                if matches!(event, PageLoadEvent::Finished) {
                    let (weak, prepared) = (weak.clone(), prepared.clone());
                    let _ = slint::invoke_from_event_loop(move || {
                        if weak.upgrade().is_some() && MADE.get() == made {
                            reached("page loaded");
                            if purpose == Purpose::Check {
                                check::page_loaded();
                            }
                            place(&prepared, purpose, made);
                        }
                    });
                }
            })
            .with_html(print_view::page())
            .with_incognito(true)
            .with_bounds(area(1.0))
            .with_visible(!system::DRAWS_HIDDEN)
            .build_as_child(&app.window().window_handle())
    });
    match built {
        Ok(view) => {
            crate::webviews::scripts_settled(&view);
            #[cfg(target_os = "linux")]
            if purpose == Purpose::Check {
                crate::webviews::icon_again(&view);
            }
            VIEW.set(Some(view));
            reached("page made");
        }
        Err(error) => {
            log::warn!("no webview for the mail picture: {}", crate::webviews::failure(&error));
            failed("no webview");
        }
    }
}

fn place(prepared: &PrintDocument, purpose: Purpose, made: u64) {
    let Some(script) = print_view::placing(prepared) else { return failed("no script") };
    VIEW.with_borrow(|view| {
        let Some(view) = view else { return };
        let done = view.evaluate_script_with_callback(&script, move |_| {
            let _ = slint::invoke_from_event_loop(move || {
                if MADE.get() == made {
                    reached("mail placed");
                    measure(purpose, made);
                }
            });
        });
        if done.is_err() {
            failed("not placed");
        }
    });
}

fn measure(purpose: Purpose, made: u64) {
    VIEW.with_borrow(|view| {
        let Some(view) = view else { return };
        let done = view.evaluate_script_with_callback(MEASURE, move |measured| {
            let (height, cut) = drawn_height(&measured);
            let _ = slint::invoke_from_event_loop(move || {
                if MADE.get() == made {
                    reached("measured");
                    log::debug!("the mail picture is {height:.0} points high");
                    sized(height, cut, purpose, made);
                }
            });
        });
        if done.is_err() {
            failed("not measured");
        }
    });
}

fn sized(height: f64, cut: bool, purpose: Purpose, made: u64) {
    VIEW.with_borrow(|view| {
        if let Some(view) = view {
            crate::webviews::place_at(view, area(height));
        }
    });
    Timer::single_shot(SETTLES, move || {
        if MADE.get() != made {
            return;
        }
        reached("drawing asked for");
        let asked = VIEW.with_borrow(|view| {
            view.as_ref().is_some_and(|view| {
                system::capture(view, WIDTH, height, move |png| {
                    // The webview goes on a later turn of the event loop, never inside its own callback: WebView2
                    // is still in the call that brought the picture.
                    let _ = slint::invoke_from_event_loop(move || {
                        if MADE.get() != made {
                            return;
                        }
                        reached("drawn");
                        go_away();
                        match png {
                            Some(png) => deliver(&Picture { png, cut }, purpose),
                            None => failed("not drawn"),
                        }
                    });
                })
            })
        });
        if !asked {
            failed("no capture");
        }
    });
}

#[cfg(test)]
mod tests;
