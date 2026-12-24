use super::*;
use std::{fs, path::Path};

fn same(key: &str) -> String {
    key.to_string()
}

#[test]
fn every_tab_is_shown_with_no_query() {
    assert_eq!(shown(&same, "").len(), all().count());
}

#[test]
fn a_heading_stands_only_above_the_first_of_a_group() {
    let rows = shown(&same, "");
    assert_eq!(rows.iter().filter(|row| !row.heading.is_empty()).count(), GROUPS.len());
}

#[test]
fn a_search_also_looks_in_what_a_tab_is_about() {
    let rows = shown(&same, "signOut");
    assert_eq!(rows.iter().map(|row| row.id.as_str()).collect::<Vec<_>>(), ["overview", "accounts"]);
}

#[test]
fn the_page_that_checks_proofs_is_there_only_in_a_build_that_has_it() {
    assert_eq!(find("printCheck").is_some(), cfg!(feature = "proofs"));
}

#[test]
fn tab_ids_are_not_repeated() {
    let mut ids: Vec<&str> = all().map(|tab| tab.id).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), all().count());
}

/// What puts a setting, or a heading above some, on a page.
const KINDS: [&str; 11] =
    ["section", "switch", "segmented", "swatches", "choice", "field", "area", "flag", "pick", "listed", "mail_switch"];

/// What stands between the parentheses of a call, from just past the first.
fn arguments(text: &str) -> &str {
    let mut open = 1;
    let end = text.find(|letter| {
        open += i32::from(letter == '(') - i32::from(letter == ')');
        open == 0
    });
    text.split_at(end.expect("the call ends")).0
}

/// The names of the settings in the code of a page: the first text by key in each call that makes one.
fn named<'a>(code: &'a str, known: &str) -> Vec<&'a str> {
    let mut names = Vec::new();
    for kind in KINDS {
        for (start, call) in code.match_indices(&format!("{kind}(")) {
            let (before, after) = code.split_at(start);
            if before.ends_with("fn ") || before.ends_with(|letter: char| letter.is_alphanumeric() || letter == '_') {
                continue;
            }
            let texts = arguments(after.split_at(call.len()).1).split('"').skip(1).step_by(2);
            names.extend(texts.into_iter().find(|text| known.contains(&format!("key == \"{text}\""))));
        }
    }
    names
}

/// The files of the interface's words, one after another. Those of the proofs' page are apart, for a build without them
/// has none.
fn words() -> String {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("ui");
    let files = ["say.slint", "account_words.slint", "proofs/words.slint"];
    files.map(|file| fs::read_to_string(folder.join(file)).unwrap()).concat()
}

/// A page is drawn only once it is opened, and many ask Proton first, so the search goes by the lists above. A setting
/// left out of them could not be found by its own name, as "Stay in the tray" could not (#145).
#[test]
fn every_setting_is_found_by_its_name() {
    let app = Path::new(env!("CARGO_MANIFEST_DIR"));
    let known = words();
    let mut seen = 0;
    let mut missing = Vec::new();
    for entry in fs::read_dir(app.join("src/settings")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|end| end != "rs") {
            continue;
        }
        let code = fs::read_to_string(&path).unwrap();
        for name in named(&code, &known) {
            seen += 1;
            if shown(&same, name).is_empty() {
                missing.push(format!("{}: {name}", path.file_name().unwrap().display()));
            }
        }
    }
    assert!(seen > 90, "only {seen} settings were read");
    if !cfg!(target_os = "macos") {
        missing.retain(|line| !line.ends_with(": look.menuBarIcon"));
    }
    assert!(missing.is_empty(), "no search finds {missing:#?}");
}

/// The interface's own words by key, as a person reads them in English.
fn in_english(known: &str, key: &str) -> String {
    let after = known.split_once(&format!("key == \"{key}\" {{ return @tr(\"")).expect(key).1;
    after.split_once("\");").expect("the end of a text").0.to_string()
}

#[test]
fn the_word_tray_finds_the_setting_that_has_it() {
    let known = words();
    for typed in ["tray", "Tray ", "stay in the tray"] {
        let rows = shown(&|key| in_english(&known, key), typed);
        assert_eq!(rows.iter().map(|row| row.id.as_str()).collect::<Vec<_>>(), ["appearance"], "{typed}");
        assert_eq!(rows[0].title, "Appearance");
    }
}
