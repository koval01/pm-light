//! The heap of the system's libraries, which are written in C and do not use the program's allocator: GTK and WebKitGTK
//! on Linux, AppKit and WebKit on macOS. It keeps holes it could return, and an editor closed on Linux left some 16 MB.

#[cfg(target_os = "macos")]
#[expect(unsafe_code, reason = "a debt, counted in tests/structure.rs: a C library's own call")]
pub fn give_back() {
    unsafe extern "C" {
        fn malloc_zone_pressure_relief(zone: *mut std::ffi::c_void, goal: usize) -> usize;
    }
    // Safety: no zone means all of them, and a goal of zero means as much as there is.
    // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage
    unsafe { malloc_zone_pressure_relief(std::ptr::null_mut(), 0) };
}

/// glibc's own call. Another C library on Linux has none.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
#[expect(unsafe_code, reason = "a debt, counted in tests/structure.rs: a C library's own call")]
pub fn give_back() {
    // Safety: takes no pointers, and glibc locks each of its arenas while it looks through it, so any thread may call it
    // at any time. Zero leaves nothing spare at the heap's end.
    // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage
    unsafe { libc::malloc_trim(0) };
}

#[cfg(not(any(target_os = "macos", all(target_os = "linux", target_env = "gnu"))))]
pub const fn give_back() {}

#[cfg(all(test, target_os = "linux", target_env = "gnu", not(checked_memory)))]
mod tests;
