use super::give_back;
use crate::memory::linux::private;

const BLOCK: usize = 64 * 1024;
const BLOCKS: usize = 1024;

fn held() -> Option<u64> {
    Some(private(std::process::id())?.held / (1024 * 1024))
}

/// As a C library does: many blocks, all freed but the last, which keeps the heap from shrinking by itself.
#[test]
fn what_a_library_freed_goes_back_to_the_system() {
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
    let last = blocks.pop().expect("a block");
    for block in blocks {
        // Safety: each came from `malloc` above and is freed once.
        unsafe { libc::free(block) };
    }
    let before = held().expect("the system's own count");
    give_back();
    let after = held().expect("the system's own count");
    // Safety: as above.
    unsafe { libc::free(last) };
    assert!(before >= 60, "{before} MB held: glibc gave the blocks back by itself, and this shows nothing");
    assert!(before.saturating_sub(after) >= 40, "{before} MB before, {after} after");
}
