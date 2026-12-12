//! Scrolling the page Blitz draws: by the wheel, the trackpad, the keys and the bar beside it.

use super::glide::Glide;
use super::{SHOWN, device, moved};
use crate::{App, actions, numbers};
use slint::{ComponentHandle, winit_030::winit::event::MouseScrollDelta};
use std::{cell::Cell, time::Instant};

thread_local! {
    /// The page on its way to where the wheel or a key sent it, and when it was last moved.
    static GLIDE: Cell<Option<(Glide, Instant)>> = const { Cell::new(None) };
    /// Whether the wheel's last word came in steps, as a mouse sends it, and not finely cut, as a trackpad does.
    static IN_STEPS: Cell<bool> = const { Cell::new(false) };
}

/// How far the page is scrolled when the bar stands at `share` of its way, which a drag past an end may leave.
pub(super) fn scrolled_at(share: f32, length: u32, pane: u32) -> u32 {
    let part = u64::from(numbers::pixels(share * f32::from(u16::MAX)));
    let room = u64::from(length.saturating_sub(pane));
    u32::try_from((room * part + u64::from(u16::MAX / 2)) / u64::from(u16::MAX)).unwrap_or(u32::MAX)
}

/// The page stays where it is, wherever it was going.
pub(super) fn stand(app: &App) {
    GLIDE.set(None);
    app.set_page_gliding(false);
}

pub(super) fn scroll_to(app: &App, scrolled: u32) {
    stand(app);
    SHOWN.with_borrow_mut(|shown| shown.scrolled = scrolled);
    moved(app);
}

/// How far the shown page can be scrolled.
fn room() -> f64 {
    SHOWN.with_borrow(|shown| f64::from(shown.length.saturating_sub(shown.sight.map_or(0, |sight| sight.height))))
}

/// Sends the page on by so many of the screen's pixels. The window calls `glided` at each frame until it stands.
fn glide(app: &App, by: f64) {
    let now = Instant::now();
    let (mut glide, last) =
        GLIDE.get().unwrap_or_else(|| (Glide::from(SHOWN.with_borrow(|shown| f64::from(shown.scrolled))), now));
    glide.push(by, room());
    GLIDE.set(Some((glide, last)));
    app.set_page_gliding(true);
}

/// A frame of the window while the page is on its way.
pub(super) fn glided(app: &App) {
    let Some((mut glide, last)) = GLIDE.get() else { return stand(app) };
    let now = Instant::now();
    let (at, stands) = glide.step(now.saturating_duration_since(last).as_secs_f64(), room());
    if stands {
        stand(app);
    } else {
        GLIDE.set(Some((glide, now)));
    }
    SHOWN.with_borrow_mut(|shown| shown.scrolled = numbers::row(at));
    moved(app);
}

/// How the wheel speaks, told before the window hears of its movement.
pub fn wheel_speaks(delta: &MouseScrollDelta) {
    IN_STEPS.set(matches!(delta, MouseScrollDelta::LineDelta(..)));
}

/// The wheel or the trackpad moved by `dy` of the toolkit's lengths.
pub(super) fn wheel(app: &App, dy: f32) {
    let scale = app.window().scale_factor();
    if IN_STEPS.get() {
        return glide(app, -f64::from(dy) * f64::from(scale));
    }
    let by = device(dy.abs(), scale);
    let now = SHOWN.with_borrow(|shown| shown.scrolled);
    scroll_to(app, if dy > 0.0 { now.saturating_sub(by) } else { now.saturating_add(by) });
}

/// A key scrolls by most of a screen, as it did in the web view.
pub fn scroll_page(direction: i32) {
    let Some(app) = actions::main_window() else { return };
    let pane = SHOWN.with_borrow(|shown| shown.sight.map_or(0, |sight| sight.height));
    let by = f64::from(pane.saturating_mul(17) / 20);
    glide(&app, if direction < 0 { -by } else { by });
}

#[cfg(test)]
mod tests;
