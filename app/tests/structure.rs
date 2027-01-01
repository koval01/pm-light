//! The shape of the code, which no compiler checks: tests in files of their own, a word on what each file is for, files
//! of a size a person can hold in mind, and `unsafe` only where it has been read. A rule broken fails here with the
//! file that broke it.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

/// Past this a file is split before more is added to it, in Rust and in Slint alike (`AGENTS.md`, "AI").
const MOST_LINES: usize = 300;

/// Files that were past `MOST_LINES` when the rule came, each at most as long as it was then: they may only shrink, and
/// leave this list once they are short enough.
const STILL_LONG: &[(&str, usize)] = &[
    ("app/ui/app.slint", 3414),
    ("app/src/view.rs", 1254),
    ("app/ui/settings.slint", 1179),
    ("app/src/composer.rs", 821),
    ("app/ui/say.slint", 671),
    ("app/ui/auth.slint", 607),
    ("core/src/search.rs", 577),
    ("core/src/model.rs", 486),
    ("app/src/settings/mail_pages.rs", 560),
    ("core/src/client.rs", 540),
    ("core/src/html.rs", 537),
    ("core/src/service/mailbox.rs", 404),
    ("core/src/crypto.rs", 477),
    ("app/src/settings/app_pages.rs", 492),
    ("app/src/settings.rs", 487),
    ("core/src/service/view.rs", 480),
    ("core/src/tor.rs", 477),
    ("core/src/view.rs", 475),
    ("app/src/mail_view.rs", 468),
    ("app/src/actions.rs", 472),
    ("app/src/auth.rs", 411),
    ("app/ui/proofs/check.slint", 454),
    ("app/src/page_view.rs", 447),
    ("core/src/mapping.rs", 431),
    ("core/src/dns.rs", 420),
    ("app/src/settings/guarded_pages.rs", 415),
    ("app/src/webviews.rs", 389),
    ("app/src/memory.rs", 345),
    ("app/src/settings/account_pages.rs", 404),
    ("core/src/compose.rs", 400),
    ("core/src/safety.rs", 399),
    ("app/ui/panels.slint", 397),
    ("core/src/timing.rs", 385),
    ("core/src/service.rs", 316),
    ("core/src/mapping/settings.rs", 368),
    ("core/src/journal.rs", 367),
    ("core/src/print.rs", 341),
    ("core/src/html/hints.rs", 363),
    ("app/src/settings/filter_pages.rs", 360),
    ("app/src/soak.rs", 325),
    ("app/src/main.rs", 321),
    ("app/src/soak/actions.rs", 308),
    ("app/src/settings/rows.rs", 332),
    ("app/src/settings/program_pages.rs", 331),
    ("core/src/proofs/seal.rs", 326),
    ("core/src/service/sending.rs", 321),
    ("app/src/screen_tour.rs", 319),
];

/// What only a build that asks for it has (docs/PROOFS.md): no default, and nothing that makes a release, turns it on.
#[test]
fn the_proofs_are_off_unless_a_build_asks() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let read = |path: &str| fs::read_to_string(root.join(path)).expect(path);
    for manifest in ["core/Cargo.toml", "app/Cargo.toml"] {
        let text = read(manifest);
        assert!(text.contains("\nproofs = ["), "{manifest} has no such feature");
        assert!(!text.lines().any(|line| line.starts_with("default = ")), "{manifest} turns something on by itself");
    }
    for maker in [".github/workflows/release.yml", ".github/workflows/build.yml", "scripts/bundle-macos.sh"] {
        assert!(!read(maker).contains("proofs"), "{maker} builds with the proofs");
    }
}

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

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn files_ending(folder: &Path, ending: &str, found: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        if path.is_dir() {
            files_ending(&path, ending, found)?;
        } else if path.extension().is_some_and(|end| end == ending) {
            found.push(path);
        }
    }
    Ok(())
}

/// Every source file of both crates, by its path from the repository's root, with its text.
fn sources() -> io::Result<Vec<(String, String)>> {
    let root = root();
    let mut found = Vec::new();
    for crate_source in ["app/src", "core/src"] {
        files_ending(&root.join(crate_source), "rs", &mut found)?;
    }
    read_all(&root, found)
}

/// Every file of the window's interface, written in Slint, by its path from the repository's root, with its text.
fn interface() -> io::Result<Vec<(String, String)>> {
    let root = root();
    let mut found = Vec::new();
    files_ending(&root.join("app/ui"), "slint", &mut found)?;
    read_all(&root, found)
}

fn read_all(root: &Path, found: Vec<PathBuf>) -> io::Result<Vec<(String, String)>> {
    let mut files = Vec::new();
    for path in found {
        let name = path.strip_prefix(root).unwrap_or(&path).to_string_lossy().replace('\\', "/");
        files.push((name, fs::read_to_string(&path)?));
    }
    files.sort();
    Ok(files)
}

fn is_test_file(name: &str) -> bool {
    name.ends_with("/tests.rs") || name.ends_with("_tests.rs")
}

#[test]
fn tests_live_in_files_of_their_own() {
    let inline: Vec<String> = sources()
        .expect("the sources")
        .into_iter()
        .filter(|(_, text)| text.lines().any(|line| line.trim_start().starts_with("mod tests {")))
        .map(|(name, _)| name)
        .collect();
    assert!(inline.is_empty(), "tests belong in name/tests.rs beside name.rs: {inline:?}");
}

#[test]
fn every_file_says_what_it_is_for() {
    let silent: Vec<String> = sources()
        .expect("the sources")
        .into_iter()
        .filter(|(name, text)| !is_test_file(name) && !text.starts_with("//!"))
        .map(|(name, _)| name)
        .collect();
    assert!(silent.is_empty(), "a file begins with a `//!` line on what it is for: {silent:?}");
}

#[test]
fn files_stay_short_enough_to_read() {
    let mut too_long = Vec::new();
    let interface = interface().expect("the interface");
    for (name, text) in
        sources().expect("the sources").into_iter().filter(|(name, _)| !is_test_file(name)).chain(interface)
    {
        let lines = text.lines().count();
        let most = STILL_LONG.iter().find(|(long, _)| *long == name).map_or(MOST_LINES, |(_, then)| *then);
        if lines > most {
            too_long.push(format!("{name}: {lines} lines, at most {most}"));
        }
    }
    assert!(too_long.is_empty(), "split these before adding to them: {too_long:?}");
}

#[test]
fn the_list_of_long_files_holds_only_long_files_that_exist() {
    let mut files = sources().expect("the sources");
    files.extend(interface().expect("the interface"));
    for (name, then) in STILL_LONG {
        let lines = files.iter().find(|(file, _)| file == name).map(|(_, text)| text.lines().count());
        let lines = lines.unwrap_or_else(|| panic!("{name} is gone: take it off the list"));
        assert!(lines > MOST_LINES, "{name} is short enough now: take it off the list");
        assert!(*then > MOST_LINES, "{name} was never long");
    }
}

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

/// X11 refuses a window with no size, and GTK ends the program over it. `webviews::area` gives every webview a
/// pixel at least, so a webview's place is made there and nowhere else.
#[test]
fn every_webview_takes_its_place_from_one_function() {
    let mut elsewhere = Vec::new();
    for (name, text) in sources().expect("the sources") {
        if is_test_file(&name) || name == "app/src/webviews.rs" {
            continue;
        }
        for (number, line) in text.lines().enumerate() {
            // A `Rect` built in place, not a function that hands one back, or AppKit's of the same name.
            if line.contains("Rect {") && !line.contains("-> Rect {") && !line.contains("-> NSRect {") {
                elsewhere.push(format!("{name}:{}", number + 1));
            }
        }
    }
    assert!(elsewhere.is_empty(), "a webview's place is made outside webviews::area: {elsewhere:?}");
}

/// Slint's `show` leaves a minimised window minimised, and its `set_minimized(false)` may reach no one (on X11 neither
/// brought one back), and showing a window that is there already loses the redraw asked for: after the start, the main
/// window is shown through `bring_back.rs` alone, and drawn again there.
#[test]
fn the_window_comes_back_through_one_function() {
    let allowed = ["app/src/bring_back.rs", "app/src/main.rs"];
    let mut elsewhere = Vec::new();
    for (name, text) in sources().expect("the sources") {
        if is_test_file(&name) || allowed.contains(&name.as_str()) {
            continue;
        }
        for (number, line) in text.lines().enumerate() {
            if line.contains("app.show()") || line.contains("set_minimized(false)") {
                elsewhere.push(format!("{name}:{}", number + 1));
            }
        }
    }
    assert!(elsewhere.is_empty(), "the window is brought back outside bring_back: {elsewhere:?}");
    let text = std::fs::read_to_string(root().join("app/src/bring_back.rs")).expect("bring_back");
    let shown = text.split_once("app.show()").expect("the window is shown").1.split("\n}\n").next().expect("its end");
    assert!(shown.contains("app.window().request_redraw()"), "the window is shown and not drawn again");
    assert_eq!(text.matches("app.show()").count(), 1, "the window is shown in one place");
}

/// Fields go in the order they are written. On X11 a window takes its children along, and wry then destroys its own
/// once more, which GTK ends the program over: in anything holding both, the webview comes before the window.
#[test]
fn a_webview_is_let_go_before_its_window() {
    let mut wrong = Vec::new();
    for (name, text) in sources().expect("the sources") {
        if is_test_file(&name) {
            continue;
        }
        let mut fields: Option<(usize, Option<usize>, Option<usize>)> = None;
        for (number, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.starts_with("struct ") || line.starts_with("pub struct ") || line.starts_with("pub(crate) struct ")
            {
                fields = line.ends_with('{').then_some((number + 1, None, None));
                continue;
            }
            let Some((start, view, window)) = fields.as_mut() else { continue };
            if line == "}" {
                if let (Some(view), Some(window)) = (*view, *window)
                    && window < view
                {
                    wrong.push(format!("{name}:{start}"));
                }
                fields = None;
            } else if let Some((_, kind)) = line.split_once(':') {
                let kind = kind.trim().trim_end_matches(',');
                if kind.contains("WebView") {
                    view.get_or_insert(number);
                } else if kind.ends_with("Window") || kind.ends_with("Window>") {
                    window.get_or_insert(number);
                }
            }
        }
    }
    assert!(wrong.is_empty(), "a window is let go before its webview: {wrong:?}");
}

/// A webview kept is a `webviews::Held`, which on Linux takes its GTK widgets down before wry destroys their X11
/// window. A bare one kept anywhere else would go the other way, and GTK would end the program.
#[test]
fn every_webview_kept_is_held() {
    let mut bare = Vec::new();
    for (name, text) in sources().expect("the sources") {
        if is_test_file(&name) || name == "app/src/webviews.rs" {
            continue;
        }
        for (number, line) in text.lines().enumerate() {
            let line = line.trim();
            let kept = ["<WebView>", "<wry::WebView>"].iter().any(|kind| line.contains(kind))
                || [": WebView,", ": wry::WebView,"].iter().any(|kind| line.ends_with(kind));
            if kept {
                bare.push(format!("{name}:{}", number + 1));
            }
        }
    }
    assert!(bare.is_empty(), "a webview is kept bare, not as webviews::Held: {bare:?}");
}

/// wry on Linux sizes a webview's X11 window but not GTK's window inside it, and the page stayed at the size it was
/// made at: `webviews::place_at` sizes the page too, so every webview is placed through it.
#[test]
fn every_webview_is_placed_through_one_function() {
    let mut elsewhere = Vec::new();
    for (name, text) in sources().expect("the sources") {
        if is_test_file(&name) || name == "app/src/webviews.rs" {
            continue;
        }
        for (number, line) in text.lines().enumerate() {
            if line.contains("set_bounds(") {
                elsewhere.push(format!("{name}:{}", number + 1));
            }
        }
    }
    assert!(elsewhere.is_empty(), "a webview is placed past webviews::place_at: {elsewhere:?}");
}

/// What a row opens is settled by `row_opens`, and only `message_at` reads it: a row's own id put in the place of a
/// conversation that could not be read is refused by Proton.
#[test]
fn a_mail_opens_only_at_what_its_row_settled() -> io::Result<()> {
    let view = fs::read_to_string(root().join("app/src/view.rs"))?;
    let body = view.split("pub fn open_mail(").nth(1).and_then(|rest| rest.split("\n}\n").next()).unwrap_or_default();
    assert!(body.contains("service.message_at(target)"), "opening a mail goes around message_at");
    assert!(!body.contains("service.message("), "opening a mail reads an id of its own");
    Ok(())
}

/// macOS draws a field's caret in the selection's colour made solid, so a clear one comes out black: a field whose text
/// and caret the window draws itself showed a second caret in its corner. Such a field gives its own no width.
#[test]
fn a_field_with_a_clear_selection_draws_no_caret() {
    let folder = root().join("app/ui");
    let mut seen = 0;
    for entry in fs::read_dir(folder).expect("the interface") {
        let path = entry.expect("a file").path();
        if path.extension().is_none_or(|extension| extension != "slint") {
            continue;
        }
        let text = fs::read_to_string(&path).expect("a file of the interface");
        for field in text.split("TextInput {").skip(1) {
            // The field's own settings come before its first block.
            let own = field.split('{').next().unwrap_or_default();
            if own.contains("selection-background-color: transparent;") {
                seen += 1;
                assert!(own.contains("text-cursor-width: 0px;"), "{}: {own}", path.display());
            }
        }
    }
    assert!(seen > 0, "no such field is left, and nor is the need for this test");
}

/// The names of the rows a settings page draws to be pressed, and where each is drawn.
fn pressed_rows(text: &str) -> Vec<String> {
    let kinds = ["segmented(", "switch(", "choice(", "button(", "danger(", "link("];
    let mut found = Vec::new();
    for kind in kinds {
        for (at, _) in text.match_indices(kind) {
            // A part of a longer name is another function.
            let before = text.get(..at).and_then(|text| text.chars().next_back());
            if before.is_some_and(|letter| letter.is_alphanumeric() || letter == '_') {
                continue;
            }
            let rest = text.get(at + kind.len()..).unwrap_or_default().trim_start();
            if let Some((name, _)) = rest.strip_prefix('"').and_then(|rest| rest.split_once('"')) {
                found.push(name.to_string());
            }
        }
    }
    found
}

/// Two choices of the page of looks were drawn, and pressing them did nothing: no one had listed them.
#[test]
fn everything_drawn_to_be_pressed_in_the_settings_is_listened_to() {
    let folder = root().join("app/src/settings");
    let mut all = String::new();
    for file in fs::read_dir(&folder).expect("the settings").flatten() {
        if file.path().extension().is_some_and(|kind| kind == "rs") {
            all.push_str(&fs::read_to_string(file.path()).expect("a page"));
        }
    }
    let rows = pressed_rows(&all);
    assert!(rows.len() > 20 && rows.iter().any(|name| name == "mail-engine"), "the rows are not found: {rows:?}");
    let heard = |name: &str| {
        // `flag:telemetry` is taken by what comes before the colon.
        if let Some((kind, _)) = name.split_once(':') {
            return all.contains(&format!("strip_prefix(\"{kind}:\")"));
        }
        [format!("\"{name}\" =>"), format!("\"{name}\" |"), format!("| \"{name}\""), format!("== \"{name}\"")]
            .iter()
            .any(|form| all.contains(form.as_str()))
    };
    let deaf: Vec<_> = rows.iter().filter(|name| !heard(name)).collect();
    assert!(deaf.is_empty(), "drawn, and nothing listens: {deaf:?}");
}

/// A webview's window on X11 is a popup, which GTK gives no icon: given a toplevel's icon again, the window wry builds
/// over a foreign one ended the program (`vendor/wry/PATCHED.md`). The app builds that copy, and not the published one.
#[test]
fn webviews_on_x11_are_given_no_icon() {
    let made = std::fs::read_to_string(root().join("vendor/wry/src/webkitgtk/mod.rs")).unwrap();
    assert!(made.contains("gtk::Window::new(gtk::WindowType::Popup)"), "wry's window is no popup");
    assert!(!made.contains("WindowType::Toplevel"), "wry makes a toplevel again");
    let manifest = std::fs::read_to_string(root().join("Cargo.toml")).unwrap();
    assert!(manifest.lines().any(|line| line == r#"wry = { path = "vendor/wry" }"#), "the published wry is built");
}

/// The fuzzers are a workspace of their own, which takes nothing from the app's: without this they would try the
/// published engine, and not the copy that draws people's mail.
#[test]
fn the_fuzzers_build_the_engine_that_ships() {
    let patched = |file: &str| -> Vec<String> {
        let text = std::fs::read_to_string(root().join(file)).unwrap();
        let mut found: Vec<String> = text
            .lines()
            .filter(|line| line.starts_with("blitz-") && line.contains("vendor/"))
            .map(|line| line.replace("../vendor/", "vendor/"))
            .collect();
        found.sort();
        found
    };
    let app = patched("Cargo.toml");
    assert_eq!(app.len(), 2, "{app:?}");
    assert_eq!(patched("fuzz/Cargo.toml"), app);
}
