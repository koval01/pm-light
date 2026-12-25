//! A picture in the viewer, decoded on a worker and shrunk there to the pixels it takes: the window's renderer smooths
//! nothing it scales. Of a picture that moves, the first one stands.

use super::{NOT_SHOWN, OPEN, SHOWN};
use crate::{PreviewWindow, Say, guard, look, numbers};
use pm_light_core::file_kind::{self, Shown};
use slint::{ComponentHandle, Image, Rgba8Pixel, SharedPixelBuffer, Timer, TimerMode};
use std::{cell::Cell, sync::Arc, time::Duration};

/// The sheet's size settles before the picture is made anew for it.
const SETTLES: Duration = Duration::from_millis(150);

thread_local! {
    /// Numbers the pictures asked for: only the last one is shown.
    static ASKED: Cell<u64> = const { Cell::new(0) };
    /// The room the last one was made for, in pixels.
    static ROOM: Cell<(u32, u32)> = const { Cell::new((0, 0)) };
    static WAIT: Timer = Timer::default();
}

fn room(window: &PreviewWindow) -> (u32, u32) {
    let scale = window.window().scale_factor();
    (numbers::pixels(window.get_page_width() * scale), numbers::pixels(window.get_page_height() * scale))
}

/// The pixels a picture takes: its own size, a point for each of its pixels, or as much as there is room for.
fn fitted((width, height): (u32, u32), scale: f32, room: (u32, u32)) -> (u32, u32) {
    let (wide, high) = (f64::from(width.max(1)), f64::from(height.max(1)));
    let share = f64::from(scale).min(f64::from(room.0) / wide).min(f64::from(room.1) / high);
    (numbers::row(wide * share).max(1), numbers::row(high * share).max(1))
}

fn made(mime: &str, data: &[u8], scale: f32, room: (u32, u32)) -> Option<SharedPixelBuffer<Rgba8Pixel>> {
    let picture = file_kind::picture(mime, data)?;
    let (width, height) = fitted(picture.dimensions(), scale, room);
    let ready = look::shrink(picture, width, height);
    Some(SharedPixelBuffer::clone_from_slice(ready.as_raw(), width, height))
}

pub fn show(window: &PreviewWindow, mime: &'static str, data: &Arc<Vec<u8>>) {
    let asked = ASKED.get() + 1;
    ASKED.set(asked);
    let (weak, data, scale, room) = (window.as_weak(), data.clone(), window.window().scale_factor(), room(window));
    ROOM.set(room);
    tokio::task::spawn_blocking(move || {
        let pixels = guard::contain("a picture in the viewer", || made(mime, &data, scale, room)).flatten();
        drop(data);
        crate::memory::give_back();
        let _ = weak.upgrade_in_event_loop(move |window| {
            if ASKED.get() == asked {
                put(&window, pixels, scale);
            }
        });
    });
}

fn put(window: &PreviewWindow, pixels: Option<SharedPixelBuffer<Rgba8Pixel>>, scale: f32) {
    let Some(pixels) = pixels else {
        log::info!("a picture could not be drawn in the viewer");
        window.set_state(NOT_SHOWN);
        window.set_problem(window.global::<Say>().invoke_text("reader.previewFailed".into()));
        return;
    };
    window.set_picture_width(numbers::float(pixels.width()) / scale);
    window.set_picture_height(numbers::float(pixels.height()) / scale);
    window.set_picture(Image::from_rgba8(pixels));
    window.set_state(SHOWN);
}

/// The sheet has another size: the picture on it is made anew once the size stays.
pub fn resized() {
    WAIT.with(|wait| wait.start(TimerMode::SingleShot, SETTLES, again));
}

fn again() {
    let Some((window, shown, data)) = OPEN.with_borrow(|open| {
        let open = open.as_ref()?;
        let data = open.data.clone()?;
        Some((open.window.clone_strong(), file_kind::examine(&open.file.name, &open.file.mime, &data).shown?, data))
    }) else {
        return;
    };
    if let Shown::Picture(mime) = shown
        && mime != super::SVG
        && window.get_state() == SHOWN
        && room(&window) != ROOM.get()
    {
        show(&window, mime, &data);
    }
}

#[cfg(test)]
mod tests;
