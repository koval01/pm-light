//! A process's `/proc/<pid>/smaps_rollup`, which Linux adds up from every mapping it has.

/// The pages of a process that no other process shares, in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Private {
    /// What it wrote itself, which stays until it lets go: the memory it takes. GNOME's monitor shows the same, resident
    /// pages less shared ones, and so do Task Manager and Activity Monitor on their systems.
    pub held: u64,
    /// Pages of files as they are on the disk, mostly code: the system drops them when it needs the room.
    pub of_files: u64,
}

/// Both lines must be there and read whole, or there is no figure.
pub fn private_in(rollup: &str) -> Option<Private> {
    let field = |name: &str| -> Option<u64> {
        let line = rollup.lines().find_map(|line| line.strip_prefix(name)?.strip_prefix(':'))?;
        let kilobytes = line.trim().strip_suffix("kB")?.trim_end().parse::<u64>().ok()?;
        kilobytes.checked_mul(1024)
    };
    Some(Private { held: field("Private_Dirty")?, of_files: field("Private_Clean")? })
}

// By its path: `app/tests/memory_held.rs` takes this file in, and would look for it beside `memory`.
#[cfg(test)]
#[path = "rollup/tests.rs"]
mod tests;
