//! The memory of the page's thread: a band of a page is tens of megabytes on a sharp screen, and a run through the list
//! paints one for every mail.

use slint::{Rgb8Pixel, SharedPixelBuffer};
use std::{
    sync::mpsc::{Receiver, RecvTimeoutError},
    time::Duration,
};

/// How long nothing is asked of the thread before it tidies up: longer than the pauses of someone scrolling.
pub const QUIET: Duration = Duration::from_millis(1500);

/// The next ask, or nothing once the window has let the thread go. After a quiet while `tidy` is called, once: what a
/// thread has freed stays with it, and the window's own tidying does not reach it.
pub fn next<T>(asks: &Receiver<T>, quiet: Duration, tidy: impl FnOnce()) -> Option<T> {
    match asks.recv_timeout(quiet) {
        Ok(ask) => Some(ask),
        Err(RecvTimeoutError::Timeout) => {
            tidy();
            asks.recv().ok()
        }
        Err(RecvTimeoutError::Disconnected) => None,
    }
}

/// A painted band for the window, without how clear each point is: a page lies on white and no point of it is clear,
/// and a quarter of the memory goes.
pub fn opaque(rgba: &[u8], width: u32, rows: u32) -> SharedPixelBuffer<Rgb8Pixel> {
    let mut band = SharedPixelBuffer::<Rgb8Pixel>::new(width, rows);
    for (to, from) in band.make_mut_slice().iter_mut().zip(rgba.as_chunks::<4>().0) {
        let [red, green, blue, _] = *from;
        *to = Rgb8Pixel::new(red, green, blue);
    }
    band
}

#[cfg(test)]
mod tests;
