//! The main window brought back to the person: by the tray, by a link that arrives, by a second start, and by the long
//! run after it minimised or hid the window.
//!
//! Slint's `show` leaves a minimised window where it is: on X11 it never brought one back. Its copy of whether the
//! window is minimised also lags behind the system's, which winit's X11 side never tells when the window manager
//! minimises a window, so `set_minimized(false)` may change nothing and reach no one. The request therefore goes to
//! winit itself, as Slint's own `bring_to_front` does.

use crate::App;
use slint::{ComponentHandle, winit_030::WinitWindowAccessor};

pub fn bring_back(app: &App) {
    drop(app.show());
    app.window().with_winit_window(|window| {
        window.set_minimized(false);
        window.focus_window();
    });
}

/// Whether the windowing system has the window minimised, whatever the toolkit's copy says. `None` without a window.
pub fn minimised_on_screen(app: &App) -> Option<bool> {
    app.window().with_winit_window(slint::winit_030::winit::window::Window::is_minimized).flatten()
}
