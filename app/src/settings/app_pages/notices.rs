//! The switches of new mail notifications, on the page of the app.

use crate::{
    preferences::{self, Preferences},
    settings::rows::{SettingsRow, ghost, note, switch},
};

const SWITCH: &str = "notifications";
const DETAILS: &str = "notification-details";

pub fn rows(say: impl Fn(&str) -> String, chosen: &Preferences, refused: bool) -> Vec<SettingsRow> {
    let on = chosen.notifications;
    let mut rows = vec![switch(SWITCH, &say("settings.notifications"), &say("settings.notificationsHint"), on)];
    if on {
        let (title, hint) = (say("settings.notificationDetails"), say("settings.notificationDetailsHint"));
        rows.push(switch(DETAILS, &title, &hint, chosen.notification_details));
    }
    if on && refused {
        rows.push(note(&say("settings.notificationsRefused")));
        rows.push(ghost("system-notifications", &say("settings.notificationsOpen"), true));
    }
    rows
}

/// Whether `id` was one of these switches.
pub fn heard(id: &str, on: bool) -> bool {
    match id {
        SWITCH => preferences::change(|preferences| preferences.notifications = on),
        DETAILS => preferences::change(|preferences| preferences.notification_details = on),
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests;
