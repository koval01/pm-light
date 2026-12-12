use super::*;

#[test]
fn every_choice_on_the_page_of_looks_is_taken() {
    let mut preferences = preferences::Preferences::default();
    let mut set = |id: &str, value: i32| {
        assert!(set_look(&mut preferences, id, value), "{id} is drawn and does nothing");
        preferences.clone()
    };
    assert_eq!(set("mail-engine", 0).mail_engine, 0);
    assert_eq!(set("mail-engine", 1).mail_engine, 1);
    assert_eq!(set("mail-engine", 9).mail_engine, 1);
    assert_eq!(set("list-style", 1).list_pages, Some(false));
    assert_eq!(set("list-style", 0).list_pages, Some(true));
    assert_eq!(set("theme", 2).theme, 2);
    assert_eq!(set("palette", 3).palette, 3);
    assert_eq!(set("mail-text", 2).mail_text, 2);
    assert!(set("density", 1).compact);
    assert!(set("layout", 1).rows);
    assert!(!set("close-to-tray", 0).close_to_tray);
    assert!(set("menu-bar-icon", 1).menu_bar_icon);
    assert_eq!(set("zoom", -1).zoom, look::ZOOMS.first().copied().unwrap_or(100));
}

#[test]
fn a_choice_of_another_page_changes_nothing_here() {
    let mut preferences = preferences::Preferences::default();
    for id in ["notifications", "journal-level", "", "tor-on"] {
        assert!(!set_look(&mut preferences, id, 1), "{id}");
    }
    assert_eq!(preferences.zoom, preferences::Preferences::default().zoom);
}
