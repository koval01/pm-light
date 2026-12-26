//! Locks the app when it has been left alone. Only matters once an app password is set.
//!
//! Left alone is any of three: the window without focus, the machine asleep, or no input at all (`idle`). The window's
//! focus alone was not enough: a window left in front of everything kept it, and the mail on it stayed open.

use crate::{
    App, auth, guard, preferences,
    sync::{WAKE_GAP, elapsed},
};
use parking_lot::Mutex;
use pm_light_core::accounts::Accounts;
use slint::{ComponentHandle as _, Weak};
use std::{
    thread,
    time::{Duration, Instant, SystemTime},
};

const BEAT: Duration = Duration::from_secs(5);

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

/// Asked for whatever is on screen, and `lock` says whether there is anything to lock: with Proton silent the account on
/// screen is not open, and yet the password's key and the other accounts are here.
fn check(accounts: &'static Accounts, app: &Weak<App>, minutes: u64, asleep: Duration) {
    let away = AWAY_SINCE.lock().map(|since| since.elapsed());
    if is_due(minutes, away, asleep, crate::idle::since_last_input()) && accounts.lock() {
        let _ = app.upgrade_in_event_loop(move |app| auth::locked(accounts, &app));
    }
}

/// How long the machine slept, from how long ago the last beat was.
fn slept(since_beat: Duration) -> Duration {
    if since_beat >= WAKE_GAP { since_beat } else { Duration::ZERO }
}

/// Calls `work` at every beat, for as long as the program runs, with how long the machine slept before it. A panic in it
/// ends that one call.
fn at_every(beat: Duration, work: impl Fn(Duration) + Send + 'static) -> std::io::Result<thread::JoinHandle<()>> {
    thread::Builder::new().name("auto-lock".into()).spawn(move || {
        let mut last = SystemTime::now();
        loop {
            thread::sleep(beat);
            let since_beat = elapsed(last);
            last = SystemTime::now();
            guard::contain("the auto-lock", || work(slept(since_beat)));
        }
    })
}

/// On a thread of its own: beside the checks of the mail, the lock waited for as long as Proton took to answer.
pub fn start(accounts: &'static Accounts, app: &App) {
    let app = app.as_weak();
    let spawned = at_every(BEAT, move |asleep| check(accounts, &app, preferences::get().auto_lock_minutes, asleep));
    if spawned.is_err() {
        log::error!("no auto-lock");
    }
}

#[cfg(test)]
mod tests;
