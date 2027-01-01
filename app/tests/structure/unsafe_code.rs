//! How much `unsafe` the app still has, where, and why: a count that only goes down.

use super::{is_test_file, root, sources};
use std::fs;

/// What `unsafe` is left in the app: a debt to be paid off, not a permission. The goal is none outside the tests. Each
/// line says how many blocks a file has, and what stands in the way of a crate that does the same safely. The numbers
/// may only go down, and no file is added. The core has none, and forbids it.
const UNSAFE_READ: &[(&str, usize, &str)] = &[
    (
        "app/src/incoming.rs",
        3,
        "links opened with the app come to a method of winit's delegate, and adding one is the Objective-C runtime's C call",
    ),
    (
        "app/src/mail_picture/macos.rs",
        5,
        "AppKit and WebKit calls that objc2 marks unsafe, as their pointers and options may be wrong",
    ),
    ("app/src/mail_picture/windows.rs", 1, "a call on WebView2's interface, every one of which its crate marks unsafe"),
    ("app/src/mail_view/layer.rs", 3, "WebKit's snapshot and AppKit's PNG, which objc2 marks unsafe"),
    (
        "app/src/memory.rs",
        5,
        "reading a process's memory and its name are C calls, and no crate already here wraps them",
    ),
    ("app/src/memory/freed.rs", 1, "mimalloc's own call to give memory back, which its crate does not wrap"),
    (
        "app/src/memory/system_heap.rs",
        2,
        "the C libraries' own calls to give memory back, which no crate already here wraps",
    ),
    ("app/src/menu.rs", 1, "sending an editing action to the page, whose selector objc2 cannot check"),
    (
        "app/src/notifications/pressed/macos.rs",
        1,
        "the system tells of a pressed notification only to an Objective-C delegate, and making a class is unsafe in objc2",
    ),
    (
        "app/src/print_paper/panel.rs",
        1,
        "the print panel is put up by a call objc2 marks unsafe, as a delegate's selector may be wrong",
    ),
    (
        "app/src/print_paper/panel/sheets.rs",
        6,
        "AppKit prints what a view of the app's draws, and PDFKit reads a file only through calls objc2 marks unsafe",
    ),
    (
        "app/src/protection.rs",
        4,
        "no released crate makes Windows' calls for a library's folder, a crash report's heap and a policy, nor macOS's against debuggers",
    ),
    (
        "app/src/session/touch_id.rs",
        5,
        "a key of the Mac's chip is taken back only by a C call, and objc2 marks Touch ID's framework unsafe",
    ),
    (
        "app/src/switches.rs",
        2,
        "WebKit's switches are private, so no crate has them: each is asked about before it is sent",
    ),
    ("app/src/tray.rs", 2, "muda opens a menu at a window given as a bare pointer"),
    ("app/src/webviews/ends.rs", 2, "calls on WebView2's interface, every one of which its crate marks unsafe"),
];

/// The blocks of `unsafe` in a file's code, and those of them whose comment above gives no reason.
fn unsafe_blocks(text: &str) -> (usize, Vec<usize>) {
    let lines: Vec<&str> = text.lines().collect();
    let (mut blocks, mut unexplained) = (0, Vec::new());
    for (at, line) in lines.iter().enumerate() {
        if line.trim_start().starts_with("//") || !line.contains("unsafe {") {
            continue;
        }
        blocks += line.matches("unsafe {").count();
        let above = lines.iter().take(at).rev().map(|line| line.trim_start());
        let mut comment = above.take_while(|line| line.starts_with("//") || line.starts_with("#["));
        if !comment.any(|line| line.contains("Safety:")) {
            unexplained.push(at + 1);
        }
    }
    (blocks, unexplained)
}

/// How many blocks are left in all. It is lowered with every one that goes, and never raised.
const UNSAFE_LEFT: usize = 44;

#[test]
fn unsafe_is_denied_to_the_app_and_only_ever_grows_less() {
    let left: usize = UNSAFE_READ.iter().map(|(_, count, _)| count).sum();
    assert_eq!(left, UNSAFE_LEFT, "blocks may be moved nowhere and added nowhere");
    let main = fs::read_to_string(root().join("app/src/main.rs")).expect("the app");
    assert!(main.contains("#![cfg_attr(not(test), deny(unsafe_code))]"), "the compiler no longer refuses it");
    for (name, text) in sources().expect("the sources").iter().filter(|(name, _)| !is_test_file(name)) {
        let excused = text.contains("expect(unsafe_code");
        let listed = UNSAFE_READ.iter().any(|(file, ..)| file == name);
        assert_eq!(excused, listed, "{name}: `unsafe_code` is set aside for the listed files alone");
    }
}

#[test]
fn unsafe_stays_where_it_was_read() {
    let sources = sources().expect("the sources");
    let mut problems = Vec::new();
    for (name, text) in sources.iter().filter(|(name, _)| !is_test_file(name)) {
        let (blocks, unexplained) = unsafe_blocks(text);
        let read = UNSAFE_READ.iter().find(|(file, ..)| file == name).map_or(0, |(_, count, _)| *count);
        if blocks > read {
            problems.push(format!("{name}: {blocks} blocks, {read} read. First prove that no safe way does the same"));
        } else if blocks < read {
            problems.push(format!("{name}: {blocks} blocks left, so lower its number"));
        }
        if read == 0 && text.lines().any(|line| !line.trim_start().starts_with("//") && line.contains("unsafe ")) {
            problems.push(format!("{name}: unsafe in a file not read for it"));
        }
        problems.extend(unexplained.iter().map(|line| format!("{name}:{line}: no `Safety:` comment")));
    }
    for (name, _, reason) in UNSAFE_READ {
        if !sources.iter().any(|(file, _)| file == name) || reason.is_empty() {
            problems.push(format!("{name}: gone, or listed without a reason"));
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
fn a_block_is_counted_and_its_comment_looked_for() {
    let explained = "// Safety: takes nothing.\n// nosemgrep: x\nlet a = unsafe { f() };\n";
    assert_eq!(unsafe_blocks(explained), (1, Vec::new()));
    assert_eq!(unsafe_blocks("let a = 1;\nlet b = unsafe { f() };\n// unsafe { g() }\n"), (1, vec![2]));
}

#[test]
fn the_core_forbids_unsafe() {
    let core = fs::read_to_string(root().join("core/src/lib.rs")).expect("the core");
    assert!(core.contains("#![cfg_attr(not(test), forbid(unsafe_code))]"), "the core forbids unsafe code");
}
