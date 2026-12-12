//! Menus that open from the window: More, labels, moving, snoozing, the sender of a letter, a choice from a list. What
//! each holds is decided once, the same on every system (`tray.rs`). macOS and Windows show it as their own menu. On
//! Linux `muda` can show a menu only over a GTK window, and the window is winit's, so those menus never opened there:
//! Linux gets a small window of the app's own (`MenuWindow`), at the pointer, above the mail's webview, which a menu
//! drawn inside the main window would sit under.

#[cfg(any(target_os = "linux", test))]
use crate::MenuLine;
#[cfg(any(target_os = "linux", test))]
use slint::SharedString;

/// One line of a menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Entry {
    /// A line to choose. `tick` is `None` for a plain one, and whether it is ticked for one that can be.
    Item { id: String, text: String, tick: Option<bool> },
    /// A thin rule between groups.
    Rule,
}

impl Entry {
    pub fn item(id: impl Into<String>, text: impl Into<String>) -> Self {
        Self::Item { id: id.into(), text: text.into(), tick: None }
    }

    pub fn tick(id: impl Into<String>, text: impl Into<String>, on: bool) -> Self {
        Self::Item { id: id.into(), text: text.into(), tick: Some(on) }
    }
}

/// A part of the screen, in its pixels.
#[cfg(any(target_os = "linux", test))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Where a menu of `size` goes when asked for at `pointer`: its corner at the pointer, as a system menu's is, turned to
/// the other side where it would leave the screen, and held inside the screen where it is larger than the room on
/// either side.
#[cfg(any(target_os = "linux", test))]
pub fn placed(pointer: (i32, i32), size: (u32, u32), screen: Area) -> (i32, i32) {
    (along(pointer.0, size.0, screen.x, screen.width), along(pointer.1, size.1, screen.y, screen.height))
}

#[cfg(any(target_os = "linux", test))]
fn along(at: i32, length: u32, start: i32, room: u32) -> i32 {
    let length = i32::try_from(length).unwrap_or(i32::MAX);
    let end = start.saturating_add(i32::try_from(room).unwrap_or(i32::MAX));
    let first = if at.saturating_add(length) > end && at.saturating_sub(length) >= start {
        at.saturating_sub(length)
    } else {
        at
    };
    // Larger than the screen: its start shows, which holds the first lines.
    first.min(end.saturating_sub(length)).max(start)
}

/// The lines a `MenuWindow` draws, with stray or doubled rules dropped so that a single key step always lands on an
/// item, and whether any item carries a tick column.
#[cfg(any(target_os = "linux", test))]
pub fn prepared(entries: &[Entry]) -> (Vec<MenuLine>, bool) {
    let mut lines = Vec::with_capacity(entries.len());
    let mut has_items = false;
    let mut has_ticks = false;
    for entry in entries {
        match entry {
            Entry::Item { id, text, tick } => {
                has_items = true;
                has_ticks |= tick.is_some();
                lines.push(MenuLine {
                    id: SharedString::from(id.as_str()),
                    text: SharedString::from(text.as_str()),
                    ticked: tick.unwrap_or(false),
                    rule: false,
                });
            }
            Entry::Rule => {
                if lines.last().is_some_and(|previous: &MenuLine| !previous.rule) {
                    lines.push(MenuLine {
                        id: SharedString::new(),
                        text: SharedString::new(),
                        ticked: false,
                        rule: true,
                    });
                }
            }
        }
    }
    if lines.last().is_some_and(|last| last.rule) {
        lines.pop();
    }
    if !has_items {
        lines.clear();
    }
    (lines, has_ticks)
}

#[cfg(not(target_os = "linux"))]
pub const fn close() {}

#[cfg(target_os = "linux")]
pub use shown::{close, focus_changed, opening_menu, pointer_moved, pressed_in, show};

#[cfg(target_os = "linux")]
mod shown {
    use super::{Area, Entry, placed, prepared};
    use crate::{MenuWindow, Theme, modal};
    use slint::{
        ComponentHandle, LogicalSize, ModelRc, PhysicalPosition, PhysicalSize, Timer, VecModel,
        winit_030::{WinitWindowAccessor, winit::window::WindowId},
    };
    use std::{
        cell::{Cell, RefCell},
        rc::Rc,
        time::Duration,
    };

    /// Room kept around a long menu so that it never touches the screen's top and bottom edges at once.
    const SCREEN_MARGIN: u32 = 16;
    /// When the display's bounds are not told (as on Wayland), a long list still stops here and scrolls.
    const FALLBACK_MOST_HEIGHT: f32 = 600.0;
    const MOST_WINDOWS: usize = 8;

    struct Open {
        window: MenuWindow,
        number: u64,
    }

    thread_local! {
        static OPEN: RefCell<Option<Open>> = const { RefCell::new(None) };
        static NEXT_NUMBER: Cell<u64> = const { Cell::new(1) };
        /// The last place of the pointer over each of the app's windows, in that window's pixels.
        static POINTERS: RefCell<Vec<(WindowId, (i32, i32))>> = const { RefCell::new(Vec::new()) };
        /// Set while `MenuWindow::new` makes its window adapter, for the hook in `main.rs`.
        static MAKING: Cell<bool> = const { Cell::new(false) };
    }

    fn menu_window_id() -> Option<WindowId> {
        OPEN.with_borrow(|open| {
            open.as_ref()?.window.window().with_winit_window(slint::winit_030::winit::window::Window::id)
        })
    }

    fn is_menu(window: WindowId) -> bool {
        menu_window_id() == Some(window)
    }

    /// From `shortcuts.rs`, for every move of the pointer over one of the app's windows. Moves inside the menu itself
    /// are ignored so that the window behind it keeps the pointer place it had.
    pub fn pointer_moved(window: WindowId, x: f64, y: f64) {
        if is_menu(window) {
            return;
        }
        let at = (crate::numbers::place(x), crate::numbers::place(y));
        POINTERS.with_borrow_mut(|pointers| {
            if let Some(saved) = pointers.iter_mut().find(|(id, _)| *id == window) {
                saved.1 = at;
                return;
            }
            if pointers.len() >= MOST_WINDOWS {
                pointers.remove(0);
            }
            pointers.push((window, at));
        });
    }

    /// From `shortcuts.rs`: clicking anywhere in another window of the app dismisses an open menu, even without a
    /// window manager moving focus.
    pub fn pressed_in(window: WindowId) {
        if menu_window_id().is_some_and(|menu| menu != window) {
            close();
        }
    }

    /// From `shortcuts.rs`: a menu that loses the focus closes, as a system menu does when one clicks elsewhere.
    pub fn focus_changed(window: WindowId, focused: bool) {
        if !focused && is_menu(window) {
            close();
        }
    }

    /// Whether the window adapter being made now is a menu's.
    pub fn opening_menu() -> bool {
        MAKING.get()
    }

    pub fn close() {
        // Out of the cell first: hiding runs the window's callbacks, which may reach for `OPEN`, and dropping waits for
        // the current dispatch to finish.
        let Some(open) = OPEN.take() else { return };
        let _ = open.window.hide();
        Timer::single_shot(Duration::ZERO, move || drop(open));
    }

    /// Where `parent`'s pointer is on the screen, or `parent`'s middle when the pointer was never over it (a menu asked
    /// for by a key), and the screen `parent` is on. None when the display server hides global positions.
    fn anchor(parent: &slint::Window) -> Option<((i32, i32), Area)> {
        parent.with_winit_window(|window| {
            let corner = window.inner_position().ok()?;
            let inner = window.inner_size();
            let pointer =
                POINTERS.with_borrow(|pointers| pointers.iter().find(|(id, _)| *id == window.id()).map(|(_, at)| *at));
            let (x, y) = pointer.unwrap_or_else(|| {
                (i32::try_from(inner.width / 2).unwrap_or(0), i32::try_from(inner.height / 2).unwrap_or(0))
            });
            let monitor = window.current_monitor()?;
            let (place, size) = (monitor.position(), monitor.size());
            let screen = Area { x: place.x, y: place.y, width: size.width, height: size.height };
            Some(((corner.x.saturating_add(x), corner.y.saturating_add(y)), screen))
        })?
    }

    fn scale_of(parent: &slint::Window) -> f32 {
        parent
            .with_winit_window(|window| crate::numbers::scale(window.scale_factor()))
            .unwrap_or_else(|| parent.scale_factor().max(1.0))
    }

    /// Shows `entries` beside `parent`'s pointer. `chosen` gets the id of the line chosen, once the menu has gone.
    pub fn show(parent: &slint::Window, entries: &[Entry], chosen: impl Fn(&str) + 'static) {
        close();
        let (lines, has_ticks) = prepared(entries);
        if lines.is_empty() {
            return;
        }
        MAKING.set(true);
        let made = MenuWindow::new();
        MAKING.set(false);
        let Ok(menu) = made else {
            log::warn!("a menu could not be made");
            return;
        };
        crate::look::dress(&menu.global::<Theme>());
        let count = lines.len();
        menu.set_has_ticks(has_ticks);
        menu.set_lines(ModelRc::from(Rc::new(VecModel::from(lines))));
        let chosen = Rc::new(chosen);
        menu.on_chosen(move |id| {
            close();
            // Once the menu has let go: a choice may open a window of its own.
            let (chosen, id) = (chosen.clone(), id.to_string());
            Timer::single_shot(Duration::ZERO, move || chosen(&id));
        });
        menu.on_dismissed(close);
        menu.window().on_close_requested(|| {
            close();
            slint::CloseRequestResponse::KeepWindowShown
        });
        let scale = scale_of(parent);
        let wanted = LogicalSize::new(menu.get_wanted_width(), menu.get_wanted_height()).to_physical(scale);
        if let Some((pointer, screen)) = anchor(parent) {
            let width = wanted.width.min(screen.width.saturating_sub(SCREEN_MARGIN)).max(1);
            let height = wanted.height.min(screen.height.saturating_sub(SCREEN_MARGIN)).max(1);
            let (x, y) = placed(pointer, (width, height), screen);
            menu.window().set_size(PhysicalSize::new(width, height));
            menu.window().set_position(PhysicalPosition::new(x, y));
        } else {
            let most = LogicalSize::new(menu.get_wanted_width(), FALLBACK_MOST_HEIGHT).to_physical(scale);
            menu.window().set_size(PhysicalSize::new(wanted.width.max(1), wanted.height.min(most.height).max(1)));
        }
        menu.invoke_begin();
        if menu.show().is_err() {
            log::warn!("a menu could not be shown");
            return;
        }
        let number = NEXT_NUMBER.get();
        NEXT_NUMBER.set(number.wrapping_add(1));
        modal::after_show(&menu, move |menu| {
            let still_this_one = OPEN.with_borrow(|open| open.as_ref().is_some_and(|open| open.number == number));
            if still_this_one {
                menu.window().with_winit_window(slint::winit_030::winit::window::Window::focus_window);
                menu.invoke_begin();
            }
        });
        log::info!("a menu of {count} lines opened");
        OPEN.set(Some(Open { window: menu, number }));
    }
}

#[cfg(test)]
mod tests;
