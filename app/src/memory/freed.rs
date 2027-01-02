//! The allocator, and what the program has freed handed back to the system. An allocator may keep it otherwise, and the
//! figure a person sees is then several times what the program needs. `app/tests/memory_held.rs` takes this file in by
//! its path, and holds it to a limit.

use std::{
    cell::Cell,
    time::{Duration, Instant},
};

// AddressSanitizer sees only the system's allocator: a build for it (`--cfg checked_memory`) leaves both others out.
#[cfg(all(not(checked_memory), any(target_os = "macos", target_os = "linux")))]
#[global_allocator]
static ALLOCATOR: tikv_jemallocator::Jemalloc = tikv_jemallocator::Jemalloc;

#[cfg(all(not(checked_memory), target_os = "windows"))]
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

/// Hands what this thread has freed back to the system, for a thread with nothing left to do.
#[cfg(all(not(checked_memory), target_os = "windows"))]
#[expect(unsafe_code, reason = "a debt, counted in tests/structure.rs: mimalloc's crate does not wrap its own call")]
pub fn give_back() {
    unsafe extern "C" {
        /// From `mimalloc`, which the program is linked with.
        fn mi_collect(force: bool);
    }
    // Safety: takes no pointers. Forced, it also tidies what ended threads left behind and the arenas the whole program
    // shares, which mimalloc guards itself, so any thread may call it at any time.
    // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage
    unsafe { mi_collect(true) };
}

/// jemalloc gives back as it goes, and so does the system's allocator in a build for `AddressSanitizer`.
#[cfg(any(checked_memory, not(target_os = "windows")))]
pub const fn give_back() {}

/// How long a worker keeps what it has freed, at the least: giving back takes time of its own.
const WORKER_KEEPS: Duration = Duration::from_secs(2);

/// Whether a thread that last gave back at `before` does so again `now`.
fn is_due(before: Option<Instant>, now: Instant) -> bool {
    before.is_none_or(|before| now.saturating_duration_since(before) >= WORKER_KEEPS)
}

/// A worker that goes to rest hands back what it has freed: it stays with the thread, where the window's own tidying does
/// not reach it, and putting a mail's pictures together frees megabytes.
pub fn worker_rests() {
    thread_local! {
        static BEFORE: Cell<Option<Instant>> = const { Cell::new(None) };
    }
    let now = Instant::now();
    if is_due(BEFORE.get(), now) {
        BEFORE.set(Some(now));
        give_back();
    }
}

// By its path: the test that takes this file in would look for it beside `memory`.
#[cfg(test)]
#[path = "freed/tests.rs"]
mod tests;
