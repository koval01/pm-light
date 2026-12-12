//! How long the person has left the machine alone: no key, no click, no move of the pointer.
//!
//! The lock needs this beside the window's focus. A window left in front of everything keeps its focus however long
//! no one is there, and the mail on it stays open. macOS and Windows count input anywhere, in the mail's own webview
//! too, which the app's window never sees. Elsewhere only what reaches the app's window counts, so reading a long mail
//! by scrolling alone may lock it sooner than asked: a lock too early, never one too late.

use parking_lot::Mutex;
use std::time::{Duration, Instant};

/// The last input the app's own window received.
static TOUCHED: Mutex<Option<Instant>> = Mutex::new(None);

/// A key, a click or a move reached the app's window.
pub fn touched() {
    *TOUCHED.lock() = Some(Instant::now());
}

/// Since the last input the app knows of: the system's count where there is one, and the window's own.
pub fn since_last_input() -> Option<Duration> {
    let own = TOUCHED.lock().map(|at| at.elapsed());
    shorter(own, system::since_last_input())
}

/// The shorter of two measures, either of which may be missing: input seen by either one is input.
pub fn shorter(first: Option<Duration>, second: Option<Duration>) -> Option<Duration> {
    match (first, second) {
        (Some(first), Some(second)) => Some(first.min(second)),
        (one, None) | (None, one) => one,
    }
}

#[cfg(target_os = "macos")]
mod system {
    use objc2_core_graphics::{CGEventSource, CGEventSourceStateID, CGEventType};
    use std::time::Duration;

    /// `kCGAnyInputEventType`.
    const ANY_INPUT: CGEventType = CGEventType(u32::MAX);

    /// Input from every source of this login session.
    pub fn since_last_input() -> Option<Duration> {
        let session = CGEventSourceStateID::CombinedSessionState;
        super::from_seconds(CGEventSource::seconds_since_last_event_type(session, ANY_INPUT))
    }
}

#[cfg(windows)]
mod system {
    use std::time::Duration;
    use windows_sys::Win32::{
        System::SystemInformation::GetTickCount,
        UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO},
    };

    pub fn since_last_input() -> Option<Duration> {
        let mut info = LASTINPUTINFO { cbSize: u32::try_from(size_of::<LASTINPUTINFO>()).ok()?, dwTime: 0 };
        // Safety: the structure is ours, of the size it says, and lives for the call.
        // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage
        if unsafe { GetLastInputInfo(&raw mut info) } == 0 {
            return None;
        }
        // Safety: takes nothing.
        // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage
        let now = unsafe { GetTickCount() };
        Some(super::between_ticks(info.dwTime, now))
    }
}

#[cfg(not(any(target_os = "macos", windows)))]
mod system {
    pub const fn since_last_input() -> Option<std::time::Duration> {
        None
    }
}

/// The system's figure, if it is one: a negative or broken one counts as nothing known.
#[cfg_attr(all(not(target_os = "macos"), not(test)), expect(dead_code, reason = "only macOS counts in seconds"))]
fn from_seconds(seconds: f64) -> Option<Duration> {
    Duration::try_from_secs_f64(seconds).ok()
}

/// Milliseconds since start on a counter that wraps every 49.7 days.
#[cfg_attr(all(not(windows), not(test)), expect(dead_code, reason = "only Windows counts in ticks"))]
fn between_ticks(then: u32, now: u32) -> Duration {
    Duration::from_millis(u64::from(now.wrapping_sub(then)))
}

#[cfg(test)]
mod tests;
