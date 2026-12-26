//! The switches of this computer's own that the long run turns, and the one it keeps on.

use crate::{App, Settings, accounts, preferences, settings};
use pm_light_core::Service;
use slint::ComponentHandle;
use std::sync::Arc;

/// Each with the settings page that hears it, and how many places it has.
const SWITCHES: [(&str, &str, u64); 7] = [
    ("appearance", "density", 2),
    ("appearance", "layout", 2),
    ("appearance", "mail-text", 3),
    ("appearance", "list-style", 2),
    ("appearance", "theme", 3),
    ("appearance", "close-to-tray", 2),
    ("application", "cover:accounts", 2),
];
/// Not among those turned at random: turned off, it erases the mail kept on disk, and all of it is asked for anew.
/// A few times in an hour, that alone would be a flood of requests that no person makes.
const MAIL_ON_DISK: (&str, &str) = ("application", "mail-on-disk");

/// The switch `pick` falls on and the place it goes to.
fn chosen(pick: u64) -> Option<(&'static str, &'static str, i32)> {
    let count = u64::try_from(SWITCHES.len()).ok()?;
    let (page, switch, places) = SWITCHES.get(usize::try_from(pick % count).ok()?).copied()?;
    Some((page, switch, i32::try_from(pick / count % places).ok()?))
}

/// Turns one of them on its page, which stays open; false when none was.
pub fn turn(service: &Arc<Service>, app: &App, pick: u64) -> bool {
    let Some((page, switch, place)) = chosen(pick) else { return false };
    settings::open(service, app, page);
    app.global::<Settings>().invoke_event(switch.into(), 0, place);
    true
}

/// A real click may have turned it off: every mail would then be asked for again to the end of the run.
pub fn keep_mail_on_disk() {
    if preferences::get().mail_on_disk {
        return;
    }
    log::info!("the long run: mail is kept on disk again");
    preferences::change(|preferences| preferences.mail_on_disk = true);
    accounts::use_mail_stores();
}

/// Once, when nothing more is asked of Proton: turned off on its page, and on again.
pub fn turn_mail_on_disk(service: &Arc<Service>, app: &App) {
    let (page, switch) = MAIL_ON_DISK;
    settings::open(service, app, page);
    app.global::<Settings>().invoke_event(switch.into(), 0, 0);
    if preferences::get().mail_on_disk {
        log::error!("the long run: the switch of mail on disk changed nothing");
    }
    keep_mail_on_disk();
    app.global::<Settings>().invoke_back();
}

#[cfg(test)]
mod tests;
