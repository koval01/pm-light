//! The shape of the code, which no compiler checks: tests in files of their own, a word on what each file is for, files
//! of a size a person can hold in mind, and `unsafe` only where it has been read. A rule broken fails here with the
//! file that broke it.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

/// Past this a file is split before more is added to it.
const MOST_LINES: usize = 500;

/// Files that grew past `MOST_LINES` before the rule, each at most as long as it was then: they may only shrink, and
/// leave this list once they are short enough.
const STILL_LONG: &[(&str, usize)] = &[
    ("app/src/view.rs", 1265),
    ("app/src/composer.rs", 867),
    ("core/src/html.rs", 634),
    ("core/src/client.rs", 598),
    ("core/src/search.rs", 578),
    ("core/src/model.rs", 572),
    ("app/src/settings/mail_pages.rs", 560),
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

/// The files where `unsafe` has been read and each block says why it is sound. The core has none, and forbids it.
const UNSAFE_READ: &[&str] = &[
    "app/src/idle.rs",
    "app/src/incoming.rs",
    "app/src/look.rs",
    "app/src/mail_picture/check/ending.rs",
    "app/src/mail_picture/macos.rs",
    "app/src/mail_picture/windows.rs",
    "app/src/mail_view/layer.rs",
    "app/src/memory.rs",
    "app/src/menu.rs",
    "app/src/modal.rs",
    "app/src/notifications.rs",
    "app/src/print_view.rs",
    "app/src/protection.rs",
    "app/src/session.rs",
    "app/src/single_instance/user.rs",
    "app/src/switches.rs",
    "app/src/tray.rs",
    "app/src/webviews/ends.rs",
];

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn rust_files(folder: &Path, found: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let path = entry?.path();
        if path.is_dir() {
            rust_files(&path, found)?;
        } else if path.extension().is_some_and(|end| end == "rs") {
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
        rust_files(&root.join(crate_source), &mut found)?;
    }
    let mut files = Vec::new();
    for path in found {
        let name = path.strip_prefix(&root).unwrap_or(&path).to_string_lossy().replace('\\', "/");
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
    for (name, text) in sources().expect("the sources").into_iter().filter(|(name, _)| !is_test_file(name)) {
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
    let files = sources().expect("the sources");
    for (name, then) in STILL_LONG {
        let lines = files.iter().find(|(file, _)| file == name).map(|(_, text)| text.lines().count());
        let lines = lines.unwrap_or_else(|| panic!("{name} is gone: take it off the list"));
        assert!(lines > MOST_LINES, "{name} is short enough now: take it off the list");
        assert!(*then > MOST_LINES, "{name} was never long");
    }
}

#[test]
fn unsafe_stays_where_it_was_read() {
    let unread: Vec<String> = sources()
        .expect("the sources")
        .into_iter()
        .filter(|(name, text)| !is_test_file(name) && !UNSAFE_READ.contains(&name.as_str()) && text.contains("unsafe "))
        .map(|(name, _)| name)
        .collect();
    assert!(unread.is_empty(), "unsafe in a file not yet read for it; read it, then list it here: {unread:?}");
    for name in UNSAFE_READ {
        let text = sources().expect("the sources").into_iter().find(|(file, _)| file == name).map(|(_, text)| text);
        assert!(
            text.is_some_and(|text| text.contains("unsafe ")),
            "{name} has no unsafe any more: take it off the list"
        );
    }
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
            // A `Rect` built in place, not a function that hands one back.
            if line.contains("Rect {") && !line.contains("-> Rect {") {
                elsewhere.push(format!("{name}:{}", number + 1));
            }
        }
    }
    assert!(elsewhere.is_empty(), "a webview's place is made outside webviews::area: {elsewhere:?}");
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
