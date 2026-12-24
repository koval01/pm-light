use super::*;

#[test]
fn the_tour_waits_only_after_a_first_start() {
    assert!(first_start().tour_pending);
    // A file from a version without the tour: its owner has used the app, and is not shown it.
    assert!(!parse(r#"{"notifications": true, "zoom": 100}"#).tour_pending);
    assert!(!parse("not json").tour_pending);
    assert!(parse(r#"{"tourPending": true}"#).tour_pending);
}

#[test]
fn the_menu_bar_icon_is_left_out_only_on_macos() {
    assert_eq!(Preferences::default().menu_bar_icon, !cfg!(target_os = "macos"));
    assert_eq!(parse(r#"{"notifications": true}"#).menu_bar_icon, !cfg!(target_os = "macos"));
    assert!(parse(r#"{"menuBarIcon": true}"#).menu_bar_icon);
}

/// Off macOS the icon is the way back to a window that stays in the tray, and goes with it: a window that closes the
/// app needs none (issue 111).
#[test]
fn off_macos_the_tray_icon_goes_with_staying_in_the_tray() {
    let with = |close_to_tray, menu_bar_icon| Preferences { close_to_tray, menu_bar_icon, ..Preferences::default() };
    assert!(with(true, false).tray_icon(false));
    assert!(!with(false, true).tray_icon(false));
    assert!(with(false, true).tray_icon(true));
    assert!(!with(true, false).tray_icon(true));
}

/// Gravatar tells a third party about the people one writes with: never on by itself.
#[test]
fn gravatar_is_off_unless_turned_on() {
    assert!(!Preferences::default().gravatar);
    assert!(!first_start().gravatar);
    assert!(!parse(r#"{"notifications": true}"#).gravatar);
    assert!(parse(r#"{"gravatar": true}"#).gravatar);
}

/// An older file covers private details unless it says otherwise; only a start with no file shows some of them.
#[test]
fn only_a_first_start_shows_private_details_by_itself() {
    assert!(Preferences::default().hide_private);
    assert_eq!(first_start().shown_private, Some(crate::private_details::shown_at_first()));
    for older in ["not json", r#"{"notifications": true}"#, r#"{"hidePrivate": false}"#] {
        assert_eq!(parse(older).shown_private, None);
        assert!(!parse(older).cover_asked);
    }
    assert_eq!(parse(r#"{"shownPrivate": ["accounts"]}"#).shown_private, Some(vec!["accounts".to_string()]));
    assert!(parse(r#"{"notifications": true}"#).hide_private);
    assert!(!parse(r#"{"hidePrivate": false}"#).hide_private);
}

#[test]
fn a_damaged_file_gives_the_defaults() {
    assert_eq!(parse("not json"), Preferences::default());
    assert_eq!(parse("[1,2]"), Preferences::default());
}

#[test]
fn a_file_of_an_older_build_keeps_what_it_has() {
    let preferences = parse(r#"{"autoLockMinutes": 15}"#);
    assert_eq!(preferences.auto_lock_minutes, 15);
    assert_eq!(preferences.mail_text, 1);
    assert!(preferences.notifications && preferences.notification_details);
    assert!(!parse(r#"{"notificationDetails": false}"#).notification_details);
}

#[test]
fn preferences_survive_a_round_trip() {
    let preferences = Preferences { palette: 3, language: "de".into(), ..Preferences::default() };
    assert_eq!(serde_json::to_string(&preferences).ok().map(|text| parse(&text)), Some(preferences));
}

/// Blitz draws mail unless the person chose the system's web view, a file from before the setting included.
#[test]
fn blitz_draws_mail_unless_asked_otherwise() {
    assert_eq!(Preferences::default().mail_engine, 1);
    assert_eq!(first_start().mail_engine, 1);
    assert_eq!(parse(r#"{"notifications": true}"#).mail_engine, 1);
    assert_eq!(parse(r#"{"mailEngine": 0}"#).mail_engine, 0);
}
