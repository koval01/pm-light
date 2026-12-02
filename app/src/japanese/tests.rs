use super::*;

#[test]
fn the_first_family_installed_is_taken() {
    let families = ["One", "Two", "Three"];
    assert_eq!(first_of(&families, |_| true), Some("One"));
    assert_eq!(first_of(&families, |family| family != "One"), Some("Two"));
    assert_eq!(first_of(&families, |_| false), None);
    assert_eq!(first_of(&[], |_| true), None);
}

#[test]
fn japanese_without_a_font_is_english_and_no_other_language_asks() {
    assert_eq!(speakable_with("ja".into(), || false), "en");
    assert_eq!(speakable_with("ja".into(), || true), "ja");
    for language in ["de", "en", "es", "fr", "pt", "ru", "", "xx"] {
        assert_eq!(speakable_with(language.into(), || panic!("asked for the fonts")), language);
    }
}

/// What the window is given is a font this system has, or nothing.
#[test]
fn the_font_found_is_one_of_those_known() {
    assert!(font().is_none_or(|family| FAMILIES.contains(&family)));
    assert!(font().is_some() || !cfg!(any(target_os = "macos", target_os = "windows")));
}
