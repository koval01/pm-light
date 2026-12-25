//! The app's processes on Linux and the memory they hold, read from `/proc`.

use super::rollup::{Private, private_in};

/// The memory held by the program and by every process under it: WebKitGTK's web and network processes, and the
/// sandbox between them and the program. Resident pages would count every library whole, GTK's and WebKit's among
/// them, and made the program alone look four times larger than on the other systems.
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
        all_processes().into_iter().filter_map(|pid| private(pid).map(|private| (pid, private.held))).collect();
    super::added_up(own, &measured)
}

/// The pages of files that only one of the counted processes maps.
pub fn of_files() -> Option<u64> {
    let found: Vec<u64> = all_processes().into_iter().filter_map(|pid| private(pid).map(|it| it.of_files)).collect();
    (!found.is_empty()).then(|| found.iter().sum())
}

/// A process that has ended, or that the system will not show, has no figure.
pub(super) fn private(pid: u32) -> Option<Private> {
    private_in(&std::fs::read_to_string(format!("/proc/{pid}/smaps_rollup")).ok()?)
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
