use super::rows;
use crate::preferences::Preferences;

fn ids(chosen: &Preferences, refused: bool) -> Vec<String> {
    rows(str::to_string, chosen, refused).iter().map(|row| row.id.to_string()).collect()
}

#[test]
fn what_a_notification_names_is_asked_only_where_there_are_any() {
    let on = Preferences::default();
    assert_eq!(ids(&on, false), ["notifications", "notification-details"]);
    assert_eq!(ids(&on, true), ["notifications", "notification-details", "", "system-notifications"]);
    let off = Preferences { notifications: false, ..on };
    assert_eq!(ids(&off, false), ["notifications"]);
    assert_eq!(ids(&off, true), ["notifications"]);
}

#[test]
fn the_switch_shows_what_was_chosen() {
    let shown = |chosen: &Preferences| rows(str::to_string, chosen, false).get(1).map(|row| row.on);
    assert_eq!(shown(&Preferences::default()), Some(true));
    assert_eq!(shown(&Preferences { notification_details: false, ..Preferences::default() }), Some(false));
}
