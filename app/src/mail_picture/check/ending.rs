//! Ends the web engine's page processes, for the picture check alone: on CI there is no person to end them in Task
//! Manager or Activity Monitor, so the check does it once the page has loaded, and the picture must come back by
//! itself. Nothing else in the app ends a process.

/// Ends every page process of the engine, and says how many it ended.
pub fn end_page_processes() -> usize {
    crate::memory::page_processes().into_iter().filter(|pid| end(*pid)).count()
}

#[cfg(unix)]
fn end(pid: u32) -> bool {
    use rustix::process::{Pid, Signal, kill_process};

    let pid = i32::try_from(pid).ok().and_then(Pid::from_raw);
    pid.is_some_and(|pid| kill_process(pid, Signal::KILL).is_ok())
}

#[cfg(windows)]
fn end(pid: u32) -> bool {
    use windows_sys::Win32::{
        Foundation::CloseHandle,
        System::Threading::{OpenProcess, PROCESS_TERMINATE, TerminateProcess},
    };
    // Safety: takes a right and a number; the handle is closed below.
    // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage
    let process = unsafe { OpenProcess(PROCESS_TERMINATE, 0, pid) };
    if process.is_null() {
        return false;
    }
    // Safety: a handle opened above with the right to end the process.
    // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage
    let ended = unsafe { TerminateProcess(process, 1) } != 0;
    // Safety: the handle came from `OpenProcess` above and is closed once.
    // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage
    unsafe { CloseHandle(process) };
    ended
}

#[cfg(not(any(unix, windows)))]
const fn end(_pid: u32) -> bool {
    false
}
