use super::give_back;
use crate::memory::linux::private;

const BLOCK: usize = 64 * 1024;
const BLOCKS: usize = 1024;

fn held() -> Option<u64> {
    Some(private(std::process::id())?.held / (1024 * 1024))
}

const ALONE: &str = "PM_LIGHT_HEAP_ALONE";

/// In a process of its own: the system counts the whole process, and what the tests beside this one take meanwhile
/// would hide what went back.
#[test]
fn what_a_library_freed_goes_back_to_the_system() {
    let name = std::thread::current().name().expect("a test's thread has its name").to_string();
    if std::env::var_os(ALONE).is_some() {
        freed_and_given_back();
        return;
    }
    let ran = std::process::Command::new(std::env::current_exe().expect("this program"))
        .args([name.as_str(), "--exact", "--nocapture"])
        .env(ALONE, "1")
        .output()
        .expect("it runs");
    let said = String::from_utf8_lossy(&ran.stdout);
    assert!(ran.status.success(), "{said}{}", String::from_utf8_lossy(&ran.stderr));
    assert!(said.contains("1 passed"), "the test itself did not run: {said}");
}

/// As a C library does: many blocks, all freed but the last, which keeps the heap from shrinking by itself.
fn freed_and_given_back() {
    let mut blocks: Vec<*mut libc::c_void> = (0..BLOCKS)
        .map(|_| {
            // Safety: a block of the size asked for, written to only within it and only if there is one.
            unsafe {
                let block = libc::malloc(BLOCK);
                assert!(!block.is_null());
                libc::memset(block, 1, BLOCK)
            }
        })
        .collect();
    let last = blocks.pop();
    for block in blocks {
        // Safety: each came from `malloc` above and is freed once.
        unsafe { libc::free(block) };
    }
    let before = held();
    give_back();
    let after = held();
    // Safety: as above.
    unsafe { libc::free(last.unwrap_or(std::ptr::null_mut())) };
    let (before, after) = (before.unwrap_or(0), after.unwrap_or(u64::MAX));
    assert!(before >= 60, "{before} MB held: glibc gave the blocks back by itself, and this shows nothing");
    assert!(before.saturating_sub(after) >= 40, "{before} MB before, {after} after");
}
