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
    use winsafe::{HPROCESS, co};

    HPROCESS::OpenProcess(co::PROCESS::TERMINATE, false, pid).is_ok_and(|process| process.TerminateProcess(1).is_ok())
}

#[cfg(not(any(unix, windows)))]
const fn end(_pid: u32) -> bool {
    false
}
