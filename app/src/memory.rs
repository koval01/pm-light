//! How much memory the app takes, for the footer. The figure is meant to be the one a system monitor
//! would add up, so it counts the webview's own processes too: a light client must not look lighter
//! than it is by leaving out what it started. Tor runs inside the program, and is in the figure.

use crate::App;
pub use freed::{give_back, worker_rests};
use slint::{ComponentHandle, Timer, TimerMode};
use std::{cell::RefCell, time::Duration};

mod freed;

const EVERY: Duration = Duration::from_secs(10);
const SETTLED: Duration = Duration::from_secs(3);
const BYTES_IN_A_MEGABYTE: u64 = 1024 * 1024;

thread_local! {
    static TIMER: RefCell<Option<Timer>> = const { RefCell::new(None) };
}

/// The system's libraries use their own heap, which keeps holes it could return.
#[cfg(target_os = "macos")]
fn give_back_system_heap() {
    unsafe extern "C" {
        fn malloc_zone_pressure_relief(zone: *mut std::ffi::c_void, goal: usize) -> usize;
    }
    // Safety: no zone means all of them, and a goal of zero means as much as there is.
    // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage
    unsafe { malloc_zone_pressure_relief(std::ptr::null_mut(), 0) };
}

#[cfg(not(target_os = "macos"))]
const fn give_back_system_heap() {}

/// The figure the footer shows, after the heaps gave back what they could: for the account check's memory rounds.
pub fn settled_megabytes() -> Option<u64> {
    give_back();
    give_back_system_heap();
    system::used().map(megabytes)
}

/// The figure taken apart, for the long run: all of it, this process's own part, and how many processes it adds up. A
/// leak in the program grows its own part; a webview's caches grow the rest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Parts {
    pub megabytes: u64,
    pub own_megabytes: u64,
    pub processes: usize,
}

/// `settled_megabytes`, taken apart.
pub fn settled_parts() -> Option<Parts> {
    give_back();
    give_back_system_heap();
    parts_now()
}

/// The figure taken apart as it stands, with nothing given back first: a peak lasts a moment.
pub fn parts_now() -> Option<Parts> {
    let (total, own, processes) = system::parts()?;
    Some(Parts { megabytes: megabytes(total), own_megabytes: megabytes(own), processes })
}

/// The whole and this process's part, each process measured once, so the part is never more than the whole.
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows", test))]
fn added_up<P: PartialEq + Copy>(own: P, measured: &[(P, u64)]) -> Option<(u64, u64, usize)> {
    let mine = measured.iter().find(|(pid, _)| *pid == own)?.1;
    Some((measured.iter().map(|(_, bytes)| bytes).sum(), mine, measured.len()))
}

/// The app and the web engine's processes under it, for the processor's time they take.
pub fn counted_processes() -> Vec<u32> {
    system::all_processes()
}

/// The engine's processes that draw pages, for a check that ends them to see the pages come back: WebKit's web content
/// processes on macOS, WebView2's browser processes under the program on Windows, whose renderers go with them, and
/// WebKitGTK's web processes on Linux.
pub fn page_processes() -> Vec<u32> {
    system::page_processes()
}

/// Every process under `own`, at any depth, whatever it is: on Linux a sandbox may stand between the program and
/// WebKit's processes.
#[cfg(any(target_os = "linux", test))]
fn descendants(own: u32, processes: &[(u32, u32)]) -> Vec<u32> {
    let mut found = vec![own];
    let mut index = 0;
    while let Some(&parent) = found.get(index) {
        for (pid, under) in processes {
            if *under == parent && !found.contains(pid) {
                found.push(*pid);
            }
        }
        index += 1;
    }
    found.retain(|pid| *pid != own);
    found
}

/// The parent's number in a line of `/proc/<pid>/stat`. The name in brackets may hold brackets and spaces itself, so
/// the fields are read after the last closing one: the state, then the parent.
#[cfg(any(target_os = "linux", test))]
fn parent_in_stat(stat: &str) -> Option<u32> {
    let (_, fields) = stat.rsplit_once(')')?;
    fields.split_whitespace().nth(1)?.parse().ok()
}

/// The private memory in a process's `/proc/<pid>/smaps_rollup`: the pages it holds that no other process shares, in
/// bytes. That is what Task Manager counts on Windows, and what is left of the resident pages once the libraries every
/// GTK program maps are taken out. Both lines must be there and read whole, or there is no figure.
#[cfg(any(target_os = "linux", test))]
fn private_in_rollup(rollup: &str) -> Option<u64> {
    let field = |name: &str| -> Option<u64> {
        let line = rollup.lines().find_map(|line| line.strip_prefix(name)?.strip_prefix(':'))?;
        let kilobytes = line.trim().strip_suffix("kB")?.trim_end().parse::<u64>().ok()?;
        kilobytes.checked_mul(1024)
    };
    field("Private_Clean")?.checked_add(field("Private_Dirty")?)
}

const fn megabytes(bytes: u64) -> u64 {
    (bytes + BYTES_IN_A_MEGABYTE / 2) / BYTES_IN_A_MEGABYTE
}

#[cfg(target_os = "macos")]
mod system {
    use libc::{RUSAGE_INFO_V0, proc_listallpids, proc_name, proc_pid_rusage, rusage_info_v0};
    use std::{mem::MaybeUninit, process};

    const MOST_PROCESSES: usize = 8192;
    const NAME_BYTES: usize = 64;
    const WEBKIT: &[u8] = b"com.apple.WebKit";
    const WEB_CONTENT: &[u8] = b"com.apple.WebKit.WebContent";

    unsafe extern "C" {
        /// Not in any header of Apple's, and so in no crate.
        fn responsibility_get_pid_responsible_for_pid(pid: i32) -> i32;
    }

    pub(super) fn footprint(pid: i32) -> Option<u64> {
        let mut usage = MaybeUninit::<rusage_info_v0>::uninit();
        // Safety: the buffer has the size this flavor writes, and is read only if the call succeeded.
        // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage
        unsafe {
            (proc_pid_rusage(pid, RUSAGE_INFO_V0, usage.as_mut_ptr().cast()) == 0)
                .then(|| usage.assume_init().ri_phys_footprint)
        }
    }

    pub(super) fn is_webkit(pid: i32) -> bool {
        named(pid, WEBKIT)
    }

    fn named(pid: i32, start: &[u8]) -> bool {
        let mut name = [0_u8; NAME_BYTES];
        // Safety: the buffer has the size given, and the call writes no more.
        // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage
        let length = unsafe { proc_name(pid, name.as_mut_ptr().cast(), u32::try_from(NAME_BYTES).unwrap_or(0)) };
        usize::try_from(length).is_ok_and(|length| name.get(..length).is_some_and(|name| name.starts_with(start)))
    }

    /// WebKit's web content processes among those `used` adds up.
    pub fn page_processes() -> Vec<u32> {
        let own = process::id();
        let counted = counted().unwrap_or_default();
        counted
            .into_iter()
            .filter(|pid| u32::try_from(*pid).is_ok_and(|pid| pid != own) && named(*pid, WEB_CONTENT))
            .filter_map(|pid| u32::try_from(pid).ok())
            .collect()
    }

    /// The physical footprint, which is what Activity Monitor calls Memory, of this program and of
    /// WebKit's processes that belong to it. The system ties those to whoever is responsible for the
    /// program, which is the program itself from the Dock, and the terminal when started from one,
    /// so the name is checked too: a terminal may be responsible for much more.
    pub fn used() -> Option<u64> {
        Some(counted()?.into_iter().filter_map(footprint).sum())
    }

    /// `used`, with this process's own part and how many processes it adds up.
    pub fn parts() -> Option<(u64, u64, usize)> {
        let own = i32::try_from(process::id()).ok()?;
        let measured: Vec<(i32, u64)> =
            counted()?.into_iter().filter_map(|pid| footprint(pid).map(|bytes| (pid, bytes))).collect();
        super::added_up(own, &measured)
    }

    pub fn all_processes() -> Vec<u32> {
        counted().unwrap_or_default().into_iter().filter_map(|pid| u32::try_from(pid).ok()).collect()
    }

    /// The processes `used` adds up: this one, and WebKit's that it is responsible for.
    pub(super) fn counted() -> Option<Vec<i32>> {
        let own = i32::try_from(process::id()).ok()?;
        // Safety: takes a number and only reads system state.
        // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage
        let responsible = |pid: i32| unsafe { responsibility_get_pid_responsible_for_pid(pid) };
        let ours = responsible(own);
        let mut pids = vec![0_i32; MOST_PROCESSES];
        let size = i32::try_from(pids.len() * size_of::<i32>()).ok()?;
        // Safety: the buffer holds `size` bytes, and the call writes no more.
        // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage
        let count = unsafe { proc_listallpids(pids.as_mut_ptr().cast(), size) };
        pids.truncate(usize::try_from(count).ok()?);
        Some(pids.into_iter().filter(|pid| *pid == own || (responsible(*pid) == ours && is_webkit(*pid))).collect())
    }
}

#[cfg(target_os = "linux")]
mod system {
    /// The private memory of the program and of every process under it: WebKitGTK's web and network processes, and
    /// the sandbox between them and the program. Resident pages would count every shared library whole, GTK's and
    /// WebKit's among them, and made the program alone look four times larger than on the other systems.
    ///
    /// In a Flatpak the portal starts WebKit's processes, not the program, and they are not under it: there the figure
    /// is the program's alone.
    pub fn used() -> Option<u64> {
        parts().map(|(total, _, _)| total)
    }

    /// `used`, with this process's own part and how many processes it adds up.
    pub fn parts() -> Option<(u64, u64, usize)> {
        let own = std::process::id();
        let measured: Vec<(u32, u64)> =
            all_processes().into_iter().filter_map(|pid| private(pid).map(|bytes| (pid, bytes))).collect();
        super::added_up(own, &measured)
    }

    /// A process that has ended, or that the system will not show, has no figure.
    pub(super) fn private(pid: u32) -> Option<u64> {
        super::private_in_rollup(&std::fs::read_to_string(format!("/proc/{pid}/smaps_rollup")).ok()?)
    }

    /// `/proc/<pid>/comm` keeps 15 bytes of a name.
    const WEB_PROCESS: &str = "WebKitWebProces";

    /// The program and all under it, however deep.
    pub fn all_processes() -> Vec<u32> {
        let mut found = under_the_program();
        found.push(std::process::id());
        found
    }

    fn under_the_program() -> Vec<u32> {
        let Ok(entries) = std::fs::read_dir("/proc") else { return Vec::new() };
        let processes: Vec<(u32, u32)> = entries
            .flatten()
            .filter_map(|entry| entry.file_name().to_str()?.parse::<u32>().ok())
            .filter_map(|pid| {
                let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
                Some((pid, super::parent_in_stat(&stat)?))
            })
            .collect();
        super::descendants(std::process::id(), &processes)
    }

    /// WebKitGTK's web processes under the program, however deep.
    pub fn page_processes() -> Vec<u32> {
        under_the_program()
            .into_iter()
            .filter(|pid| {
                std::fs::read_to_string(format!("/proc/{pid}/comm")).is_ok_and(|name| name.starts_with(WEB_PROCESS))
            })
            .collect()
    }
}

/// The processes to count on Windows: this one, and under it, at any depth, WebView2's. Its browser process is a
/// child of the program and its renderers are the browser's children, all under one name. Anything else the
/// program started, or a process that took over a number once used, is left out by the name.
#[cfg(any(target_os = "windows", test))]
fn counted(own: u32, processes: &[(u32, u32, String)], is_webview: impl Fn(&str) -> bool) -> Vec<u32> {
    let mut found = vec![own];
    let mut index = 0;
    while let Some(&parent) = found.get(index) {
        for (pid, under, name) in processes {
            if *under == parent && !found.contains(pid) && is_webview(name) {
                found.push(*pid);
            }
        }
        index += 1;
    }
    found
}

#[cfg(target_os = "windows")]
mod system {
    use std::{mem::size_of, process};
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};
    use windows_sys::Win32::{
        Foundation::CloseHandle,
        System::{
            ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX2},
            Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
        },
    };

    const WEBVIEW: &str = "msedgewebview2.exe";

    /// Every process: its number, its parent's, and the name of its program.
    pub(super) fn processes() -> Vec<(u32, u32, String)> {
        let mut system = System::new();
        // Nothing beyond what the list itself holds.
        system.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
        let parent = |process: &sysinfo::Process| process.parent().map_or(0, sysinfo::Pid::as_u32);
        let name = |process: &sysinfo::Process| process.name().to_string_lossy().into_owned();
        system.processes().iter().map(|(pid, process)| (pid.as_u32(), parent(process), name(process))).collect()
    }

    /// The private working set, which is what Task Manager calls Memory.
    pub(super) fn private_working_set(pid: u32) -> Option<u64> {
        let size = u32::try_from(size_of::<PROCESS_MEMORY_COUNTERS_EX2>()).ok()?;
        // Safety: takes a right and a number; the handle is closed below.
        // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage
        let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        if process.is_null() {
            return None;
        }
        let mut counters = PROCESS_MEMORY_COUNTERS_EX2 { cb: size, ..Default::default() };
        let buffer = (&raw mut counters).cast::<PROCESS_MEMORY_COUNTERS>();
        // Safety: the buffer is as large as `size`, which the call is told and does not exceed.
        // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage
        let read = unsafe { K32GetProcessMemoryInfo(process, buffer, size) } != 0;
        // Safety: the handle came from `OpenProcess` above and is closed once.
        // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage
        unsafe { CloseHandle(process) };
        if read { u64::try_from(counters.PrivateWorkingSetSize).ok() } else { None }
    }

    pub fn used() -> Option<u64> {
        let own = process::id();
        let pids = super::counted(own, &processes(), |name| name.eq_ignore_ascii_case(WEBVIEW));
        let total: u64 = pids.into_iter().filter_map(private_working_set).sum();
        (total > 0).then_some(total)
    }

    pub fn all_processes() -> Vec<u32> {
        super::counted(process::id(), &processes(), |name| name.eq_ignore_ascii_case(WEBVIEW))
    }

    /// WebView2's browser processes, right under the program: ending one takes its renderers and helpers with it.
    pub fn page_processes() -> Vec<u32> {
        let own = process::id();
        processes()
            .into_iter()
            .filter(|(_, parent, name)| *parent == own && name.eq_ignore_ascii_case(WEBVIEW))
            .map(|(pid, _, _)| pid)
            .collect()
    }

    /// `used`, with this process's own part and how many processes it adds up.
    pub fn parts() -> Option<(u64, u64, usize)> {
        let own = process::id();
        let measured: Vec<(u32, u64)> = super::counted(own, &processes(), |name| name.eq_ignore_ascii_case(WEBVIEW))
            .into_iter()
            .filter_map(|pid| private_working_set(pid).map(|bytes| (pid, bytes)))
            .collect();
        super::added_up(own, &measured)
    }
}

#[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
mod system {
    pub const fn used() -> Option<u64> {
        None
    }

    pub const fn parts() -> Option<(u64, u64, usize)> {
        None
    }

    pub const fn all_processes() -> Vec<u32> {
        Vec::new()
    }

    pub const fn page_processes() -> Vec<u32> {
        Vec::new()
    }
}

fn show(app: &App) {
    if let Some(bytes) = system::used() {
        app.set_memory_megabytes(i32::try_from(megabytes(bytes)).unwrap_or(i32::MAX));
    }
}

pub fn start(app: &App) {
    show(app);
    let weak = app.as_weak();
    // The very first figure comes before there is any mail to hold.
    Timer::single_shot(SETTLED, {
        let weak = weak.clone();
        move || {
            if let Some(app) = weak.upgrade() {
                show(&app);
            }
        }
    });
    let timer = Timer::default();
    timer.start(TimerMode::Repeated, EVERY, move || {
        give_back();
        give_back_system_heap();
        if let Some(app) = weak.upgrade().filter(|app| app.window().is_visible()) {
            show(&app);
        }
    });
    TIMER.set(Some(timer));
}

#[cfg(test)]
mod tests;
