//! The hardening on Unix. Nothing here checks it on Windows.
#![cfg(unix)]

use super::*;

#[test]
fn a_crash_leaves_no_core_file() {
    assert_eq!(harden_process(), [] as [&str; 0]);
    let limit = rustix::process::getrlimit(rustix::process::Resource::Core);
    assert_eq!((limit.current, limit.maximum), (Some(0), Some(0)));
}

#[cfg(all(target_os = "linux", not(checked_memory)))]
#[test]
fn no_one_else_may_read_the_process() {
    assert_eq!(harden_process(), [] as [&str; 0]);
    assert_eq!(rustix::process::dumpable_behavior(), Ok(rustix::process::DumpableBehavior::NotDumpable));
}
