use super::*;

#[test]
fn shows_nothing_for_an_empty_inbox() {
    assert_eq!(count_text(0), None);
}

#[test]
fn shows_the_count() {
    assert_eq!(count_text(27).as_deref(), Some("27"));
}

#[test]
fn caps_a_huge_count() {
    assert_eq!(count_text(12_000).as_deref(), Some("999+"));
}

#[test]
fn shows_the_most_a_menu_bar_takes_whole() {
    assert_eq!(count_text(999).as_deref(), Some("999"));
    assert_eq!(count_text(1000).as_deref(), Some("999+"));
}

/// Without a picture the window would lose its icon, and with no mail left it takes the plain one back.
#[cfg(target_os = "windows")]
#[test]
fn the_taskbar_has_a_picture_for_every_count() {
    for count in [0, 1, 27, 12_000] {
        assert!(windows::taskbar_icon(count).is_some(), "{count}");
    }
}
