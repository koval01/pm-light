//! Whom a process runs as on Windows: the security identifier of its token's user, as bytes to compare.

use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

/// The most parts a security identifier has after its authority.
const MOST_PARTS: usize = 15;

/// The person this program runs as.
pub fn own() -> Option<Vec<u8>> {
    of_process(std::process::id())
}

/// The person another process runs as. Nothing when it cannot be asked, as another account's process mostly cannot.
pub fn of_process(pid: u32) -> Option<Vec<u8>> {
    let pid = Pid::from_u32(pid);
    let mut system = System::new();
    let user = ProcessRefreshKind::nothing().with_user(UpdateKind::Always);
    system.refresh_processes_specifics(ProcessesToUpdate::Some(&[pid]), true, user);
    bytes_of(&system.process(pid)?.user_id()?.to_string())
}

/// A security identifier as Windows keeps it, from the way it is written (`S-1-5-18`): its revision, how many parts
/// follow, the authority in six bytes with the largest first, and each part in four with the smallest first. The name
/// of the pipe is made of these bytes, and stays what it was in older versions, so that a new one finds an old one.
pub(super) fn bytes_of(written: &str) -> Option<Vec<u8>> {
    let mut parts = written.strip_prefix("S-")?.split('-');
    let revision: u8 = parts.next()?.parse().ok()?;
    let authority = parts.next()?;
    let authority: u64 = match authority.strip_prefix("0x") {
        Some(digits) => u64::from_str_radix(digits, 16).ok()?,
        None => authority.parse().ok()?,
    };
    let parts: Vec<u32> = parts.map(|part| part.parse().ok()).collect::<Option<_>>()?;
    if revision != 1 || parts.is_empty() || parts.len() > MOST_PARTS {
        return None;
    }
    let [0, 0, authority @ ..] = authority.to_be_bytes() else { return None };
    let mut bytes = vec![revision, u8::try_from(parts.len()).ok()?];
    bytes.extend(authority);
    bytes.extend(parts.into_iter().flat_map(u32::to_le_bytes));
    Some(bytes)
}
