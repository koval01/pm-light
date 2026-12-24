//! What the long run does to the window itself.

use super::Action;
use crate::{App, Theme, look, preferences};
use slint::{ComponentHandle, LogicalSize};

/// What changes the window itself: its look, its size and where it is.
pub fn with_window(app: &App, action: Action, pick: u64) -> bool {
    let window = app.window();
    match action {
        Action::Look => {
            let theme = app.global::<Theme>();
            theme.set_choice(i32::try_from(pick % 3).unwrap_or(0));
            theme.set_palette(i32::try_from((pick / 3) % 6).unwrap_or(0));
        }
        Action::Zoom => {
            let zoom = look::ZOOMS.get(usize::try_from(pick % 5).unwrap_or(1)).copied().unwrap_or(100);
            preferences::change(|chosen| chosen.zoom = zoom);
            look::apply_zoom(app);
        }
        Action::Resize => {
            let width = 900.0 + crate::numbers::float_of(usize::try_from(pick % 700).unwrap_or(0));
            let height = 580.0 + crate::numbers::float_of(usize::try_from((pick / 700) % 420).unwrap_or(0));
            window.set_maximized(false);
            window.set_size(LogicalSize::new(width, height));
        }
        Action::Maximise => window.set_maximized(!window.is_maximized()),
        Action::Minimise => {
            window.set_minimized(true);
            return true;
        }
        // As closing it into the tray does, and the tray or the Dock brings it back.
        Action::Hide => {
            drop(app.hide());
            return true;
        }
        Action::FullScreen => {
            window.set_fullscreen(true);
            return true;
        }
        _ => {}
    }
    false
}
