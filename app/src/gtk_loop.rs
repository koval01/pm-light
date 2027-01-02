//! On Linux the menus, the tray icon and every webview are GTK's, while the window is winit's, as Slint draws it. GTK
//! is started once on the main thread before any of them, and its events are handed on from the window's own loop:
//! without this the first menu panics ("GTK has not been initialized") and no webview draws.

use crate::App;
use slint::{ComponentHandle as _, Timer, TimerMode};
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

/// Before the window, which follows GTK to its display, and before anything of GTK's is made. False when there is no
/// display GTK can open: the app then runs without what needs GTK, as far as it can.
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

/// winit hears every error of X11 in the program and takes it for one of its own calls'. One that the web engine's
/// driver made on GTK's connection ended the app at the next window it opened. Only those of winit's own are left to it.
fn leave_errors_of_others(window: &slint::Window) {
    use slint::winit_030::winit::platform::x11::register_xlib_error_hook;
    if std::env::var_os("PML_TRIAL_NO_HOOK").is_some() {
        return;
    }
    use wry::raw_window_handle::{HasDisplayHandle as _, RawDisplayHandle};
    let window = window.window_handle();
    let Ok(RawDisplayHandle::Xlib(own)) = window.display_handle().map(|display| display.as_raw()) else { return };
    let Some(own) = own.display.map(|display| display.as_ptr().addr()) else { return };
    register_xlib_error_hook(Box::new(move |display, _| {
        let of_others = display.addr() != own;
        if of_others {
            log::debug!("X11 refused a call that is not the window's own");
        }
        of_others
    }));
}

/// Once the event loop runs: GTK's pending events, on every turn.
pub fn pump(app: &App) {
    crate::modal::after_show(app, |app| leave_errors_of_others(app.window()));
    PUMP.with(|timer| {
        timer.start(TimerMode::Repeated, EVERY, || {
            while gtk::events_pending() {
                gtk::main_iteration_do(false);
            }
        });
    });
}
