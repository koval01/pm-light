//! Locks the app when it has been left alone. Only matters once an app password is set.
//!
//! Left alone is any of three: the window without focus, the machine asleep, or no input at all (`idle`). The window's
//! focus alone was not enough: a window left in front of everything kept it, and the mail on it stayed open.

use crate::{App, auth, preferences};
use parking_lot::Mutex;
use pm_light_core::accounts::Accounts;
use slint::Weak;
use std::time::{Duration, Instant};

static AWAY_SINCE: Mutex<Option<Instant>> = Mutex::new(None);

pub fn window_focused(focused: bool) {
    *AWAY_SINCE.lock() = (!focused).then(Instant::now);
}

/// `asleep` is how long the machine just slept: a closed laptop is away too, even if its window had
/// focus. Time asleep does not always count on the clock `Instant` reads. `idle` is the time since the last key,
/// click or move of the pointer.
fn is_due(minutes: u64, away: Option<Duration>, asleep: Duration, idle: Option<Duration>) -> bool {
    let limit = Duration::from_secs(minutes.saturating_mul(60));
    let over = |time: Option<Duration>| time.is_some_and(|time| time >= limit);
    minutes > 0 && (asleep >= limit || over(away) || over(idle))
}

pub fn check(accounts: &'static Accounts, app: &Weak<App>, asleep: Duration) {
    let away = AWAY_SINCE.lock().map(|since| since.elapsed());
    // While one is being added, the others are signed in still.
    if (accounts.open().is_signed_in() || accounts.is_adding())
        && is_due(preferences::get().auto_lock_minutes, away, asleep, crate::idle::since_last_input())
        && accounts.lock()
    {
        let _ = app.upgrade_in_event_loop(move |app| auth::locked(accounts, &app));
    }
}

#[cfg(test)]
mod tests;
