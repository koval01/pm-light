//! Keeps the mailbox current whether or not the window is on screen: this thread does the work
//! itself, so a hidden window cannot delay a notification.

use crate::{App, accounts::beside, actions, autolock, counts, notifications};
use parking_lot::Mutex;
use pm_light_core::{
    Service,
    accounts::Accounts,
    error::{Error, Link},
};
use slint::{ComponentHandle, Weak};
use std::{
    sync::Arc,
    thread,
    time::{Duration, Instant, SystemTime},
};
use tokio::runtime::Handle;

/// The cadence of Proton's own clients. Faster polling would only invite rate limits.
const PERIOD: Duration = Duration::from_secs(30);
const HEARTBEAT: Duration = Duration::from_secs(5);
/// A heartbeat this late means the machine slept: `sleep` stops with it, the wall clock does not.
const WAKE_GAP: Duration = Duration::from_secs(20);
/// Focus, waking and the menu may all ask at once.
const MIN_INTERVAL: Duration = Duration::from_secs(5);

static LAST_CHECK: Mutex<Option<Instant>> = Mutex::new(None);
static LINK: Mutex<Link> = Mutex::new(Link::Online);

fn due(since_heartbeat: Duration, since_check: Duration, period: Duration) -> bool {
    since_heartbeat >= WAKE_GAP || since_check >= period
}

fn elapsed(since: SystemTime) -> Duration {
    since.elapsed().unwrap_or_default() // a clock moved backwards counts as no time
}

fn claim_check(last: &mut Option<Instant>, now: Instant) -> bool {
    if last.is_some_and(|at| now.duration_since(at) < MIN_INTERVAL) {
        return false;
    }
    *last = Some(now);
    true
}

/// The new state, if this is news.
fn change_link(known: &mut Link, link: Link) -> Option<Link> {
    (std::mem::replace(known, link) != link).then_some(link)
}

const fn link_code(link: Link) -> i32 {
    match link {
        Link::Online => 0,
        Link::Offline => 1,
        Link::Unavailable => 2,
        Link::Untrusted => 3,
    }
}

fn report_link(app: &Weak<App>, link: Link) {
    let changed = change_link(&mut LINK.lock(), link);
    if let Some(link) = changed {
        log::info!("connection to Proton: {link:?}");
        let _ = app.upgrade_in_event_loop(move |app| app.set_link(link_code(link)));
    }
}

async fn check(service: Arc<Service>, app: Weak<App>) {
    if !service.is_signed_in() {
        return;
    }
    let answer = service.check_mail().await;
    if !crate::accounts::on_screen(&service) {
        return;
    }
    match answer {
        Ok(None) => {
            report_link(&app, Link::Online);
            service.view_confirmed();
        }
        Ok(Some(change)) => {
            report_link(&app, Link::Online);
            log::debug!("mail changed: {} new, {} unread", change.new_mail.count, change.unread);
            let asked = service.clone();
            let _ = app.upgrade_in_event_loop(move |app| {
                counts::show(&app, &change.counts);
                if change.new_mail.count > 0 {
                    notifications::announce(&app, asked, change.new_mail);
                }
            });
            service.view_reload().await;
        }
        Err(Error::SessionEnded | Error::Cancelled) => return,
        Err(error) => match error.link() {
            Some(link) => report_link(&app, link),
            None => log::warn!("mail check failed: {}", error.kind()),
        },
    }
    if *LINK.lock() == Link::Online && service.read_missed_categories().await {
        log::info!("the categories came on a later try");
        crate::auth::refresh_folders(&service, &app);
    }
}

/// Asked for by focus, the menu, and a mailbox that did not come whole when it opened.
pub fn request_check() {
    let (Some(service), Some(app)) = (actions::service(), actions::main_window()) else { return };
    if claim_check(&mut LAST_CHECK.lock(), Instant::now()) {
        tokio::spawn(check(service, app.as_weak()));
    }
}

/// The mailbox has just been read whole: Proton is there, and a check now would only ask for the same counts again.
pub fn mailbox_read(app: &Weak<App>) {
    *LAST_CHECK.lock() = Some(Instant::now());
    report_link(app, Link::Online);
}

/// When each kind of check was last begun.
struct Begun {
    synced: SystemTime,
    beside: SystemTime,
}

fn beat(accounts: &'static Accounts, app: &Weak<App>, runtime: &Handle, heartbeat: SystemTime, begun: &mut Begun) {
    let since_heartbeat = elapsed(heartbeat);
    autolock::check(accounts, app, if since_heartbeat >= WAKE_GAP { since_heartbeat } else { Duration::ZERO });
    // Offline, the light ping notices the moment Proton is back. Online, the mail check itself
    // proves the connection, so nothing is polled for nothing.
    if *LINK.lock() == Link::Offline {
        match runtime.block_on(accounts.open().ping()) {
            Ok(()) => {
                report_link(app, Link::Online);
                runtime.block_on(check(accounts.open(), app.clone()));
            }
            Err(error) => report_link(app, error.link().unwrap_or(Link::Offline)),
        }
        return;
    }
    if due(since_heartbeat, elapsed(begun.synced), PERIOD) {
        if claim_check(&mut LAST_CHECK.lock(), Instant::now()) {
            runtime.block_on(check(accounts.open(), app.clone()));
        }
        begun.synced = SystemTime::now();
    }
    // Not waited for: the heartbeat goes on while Proton takes its time.
    if due(since_heartbeat, elapsed(begun.beside), beside::PERIOD) {
        runtime.spawn(beside::check(accounts, app.clone()));
        begun.beside = SystemTime::now();
    }
}

pub fn start(accounts: &'static Accounts, app: &App) {
    let (app, runtime) = (app.as_weak(), Handle::current());
    let spawned = thread::Builder::new().name("mail-sync".into()).spawn(move || {
        let mut heartbeat = SystemTime::now();
        let mut begun = Begun { synced: heartbeat, beside: heartbeat };
        loop {
            thread::sleep(HEARTBEAT);
            beat(accounts, &app, &runtime, heartbeat, &mut begun);
            heartbeat = SystemTime::now();
        }
    });
    if spawned.is_err() {
        log::error!("no background sync");
    }
}

#[cfg(test)]
mod tests;
