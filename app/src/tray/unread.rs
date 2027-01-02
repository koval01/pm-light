//! The mail not yet read in the inbox, beside the app's icons: a title in the menu bar on macOS and Linux and a badge
//! on the Dock, and on Windows, where an icon carries no title, a dot on the tray's and the count on the taskbar's.
//! The tooltip says it everywhere.

use super::{NAME, TRAY};
use crate::App;

/// Enough for a menu bar. Anything longer means "a lot".
const MAX_SHOWN: u64 = 999;

fn count_text(unread: u64) -> Option<String> {
    match unread {
        0 => None,
        1..=MAX_SHOWN => Some(unread.to_string()),
        _ => Some(format!("{MAX_SHOWN}+")),
    }
}

pub fn show_unread(app: &App, count: u64) {
    log::debug!("unread shown: {count}");
    let text = count_text(count);
    TRAY.with_borrow(|tray| {
        if let Some(tray) = tray {
            let tooltip = text.as_ref().map_or_else(|| NAME.to_string(), |text| format!("{NAME} ({text})"));
            tray.set_title(text.as_deref());
            let _ = tray.set_tooltip(Some(tooltip));
            #[cfg(target_os = "windows")]
            let _ = tray.set_icon(windows::tray_icon(count));
        }
    });
    dock_badge(text.as_deref());
    taskbar(app, count);
}

#[cfg(target_os = "macos")]
fn dock_badge(text: Option<&str>) {
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSApplication;
    use objc2_foundation::NSString;

    let Some(marker) = MainThreadMarker::new() else {
        log::warn!("the Dock badge was asked for off the main thread");
        return;
    };
    let label = text.map(NSString::from_str);
    NSApplication::sharedApplication(marker).dockTile().setBadgeLabel(label.as_deref());
}

#[cfg(not(target_os = "macos"))]
const fn dock_badge(_text: Option<&str>) {}

#[cfg(target_os = "windows")]
fn taskbar(app: &App, count: u64) {
    use slint::{
        ComponentHandle,
        winit_030::{WinitWindowAccessor, winit::platform::windows::WindowExtWindows},
    };
    let icon = windows::taskbar_icon(count);
    app.window().with_winit_window(|window| {
        // The taskbar takes a new picture of its own only when something else of the window changes, and so it came
        // late and stayed after the mail was read. The title bar's picture, changed with it, is that something.
        window.set_taskbar_icon(icon.clone());
        window.set_window_icon(icon);
    });
}

#[cfg(not(target_os = "windows"))]
const fn taskbar(_app: &App, _count: u64) {}

#[cfg(target_os = "windows")]
mod windows {
    use super::marks;
    use slint::winit_030::winit::window::Icon;

    /// The tray's icon is 16 points across: a number there cannot be read, a dot can.
    pub fn tray_icon(count: u64) -> Option<tray_icon::Icon> {
        let mut picture = super::super::picture()?;
        if count > 0 {
            marks::dot(&mut picture);
        }
        super::super::icon_of(picture)
    }

    pub fn taskbar_icon(count: u64) -> Option<Icon> {
        let mut picture = crate::look::envelope()?;
        if let Some(text) = marks::on_icon(count) {
            marks::count(&mut picture, &text);
        }
        let (width, height) = picture.dimensions();
        Icon::from_rgba(picture.into_raw(), width, height).ok()
    }
}

#[cfg(any(target_os = "windows", test))]
mod marks;

#[cfg(test)]
mod tests;
