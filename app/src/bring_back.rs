//! The main window brought back to the person: by the tray, by a link that arrives, by a second start, and by the long
//! run after it minimised or hid the window.
//!
//! Slint's `show` leaves a minimised window where it is: on X11 it never brought one back. Its copy of whether the
//! window is minimised also lags behind the system's, which winit's X11 side never tells when the window manager
//! minimises a window, so `set_minimized(false)` may change nothing and reach no one. The request therefore goes to
//! winit itself, as Slint's own `bring_to_front` does.

use crate::App;
use slint::{ComponentHandle, winit_030::WinitWindowAccessor};

/// Shows the window and has it drawn. The first `show` of a window that is there already loses the redraw asked for
/// before it, and Slint asks for no other: on macOS the mailbox stayed on screen after signing out, deaf to every click.
pub fn show(app: &App) {
    drop(app.show());
    app.window().request_redraw();
}

pub fn bring_back(app: &App) {
    show(app);
    app.window().with_winit_window(|window| {
        window.set_minimized(false);
        window.focus_window();
    });
    // Slint's copy too: on macOS it stayed behind for seconds, with the window on the screen already.
    app.window().set_minimized(false);
}

/// Whether the windowing system has the window minimised, whatever the toolkit's copy says. `None` without a window.
pub fn minimised_on_screen(app: &App) -> Option<bool> {
    app.window().with_winit_window(slint::winit_030::winit::window::Window::is_minimized).flatten()
}

#[cfg(test)]
mod tests;
