//! On Linux the menus, the tray icon and every webview are GTK's, while the window is winit's, as Slint draws it. GTK
//! is started once on the main thread before any of them, and its events are handed on from the window's own loop:
//! without this the first menu panics ("GTK has not been initialized") and no webview draws.

use slint::{Timer, TimerMode};
use std::time::Duration;

/// About a frame: often enough for a webview to draw and take input smoothly.
const EVERY: Duration = Duration::from_millis(16);

thread_local! {
    static PUMP: Timer = Timer::default();
}

/// The displays GTK may open, in this order. The library of the webviews puts one only into a window of X11, which
/// Wayland's desktops offer as XWayland: without it there is no editor and no check by Proton. Where there is no X11
/// the app runs on Wayland all the same, and mail is read.
const DISPLAYS: &str = "x11,*";

/// Before the window, which follows GTK to its display, and before anything of GTK's is made. False when there is no display GTK can open: the app then runs without what
/// needs GTK, as far as it can.
pub fn start() -> bool {
    gtk::gdk::set_allowed_backends(DISPLAYS);
    let started = gtk::init().is_ok();
    if !started {
        log::warn!("GTK did not start");
    } else if on_x11() {
        log::info!("the window goes to X11");
    } else {
        log::warn!("there is no X11 here: the window goes to Wayland, without webviews");
    }
    started
}

pub fn on_x11() -> bool {
    use gtk::glib::object::ObjectExt as _;
    gtk::is_initialized() && gtk::gdk::Display::default().is_some_and(|display| display.is::<gdkx11::X11Display>())
}

/// Once the event loop runs: GTK's pending events, on every turn.
pub fn pump() {
    PUMP.with(|timer| {
        timer.start(TimerMode::Repeated, EVERY, || {
            while gtk::events_pending() {
                gtk::main_iteration_do(false);
            }
        });
    });
}
