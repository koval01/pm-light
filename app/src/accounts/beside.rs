//! The accounts not on screen: Proton is asked how much unread mail they have, once a minute for five, the
//! pinned before those used last, and once in ten for the others (`Accounts::to_check`), and new mail is announced under
//! the account's address. Their mail and keys are not in this process. Of new mail, its senders and
//! subjects are asked for too, unless notifications are not to name them; nothing else is.

use crate::{App, account_panel, counts, notifications};
use pm_light_core::{accounts::Accounts, error::Error};
use slint::Weak;
use std::{
    sync::atomic::{AtomicBool, AtomicU64, Ordering},
    time::Duration,
};

pub const PERIOD: Duration = Duration::from_secs(60);

static UNDER_WAY: AtomicBool = AtomicBool::new(false);
/// How many checks there were since the start: the first asks after every account.
static ROUND: AtomicU64 = AtomicU64::new(0);

/// Lets the next check begin, however this one ended.
struct Turn;

impl Turn {
    fn take() -> Option<Self> {
        (!UNDER_WAY.swap(true, Ordering::SeqCst)).then_some(Self)
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        UNDER_WAY.store(false, Ordering::SeqCst);
    }
}

/// One after another, so that several accounts do not ask at one moment.
pub async fn check(accounts: &'static Accounts, app: Weak<App>) {
    if accounts.resting().is_empty() {
        return;
    }
    let Some(_turn) = Turn::take() else { return };
    for (slot, service) in accounts.to_check(ROUND.fetch_add(1, Ordering::SeqCst)) {
        match service.check_beside().await {
            Ok(Some(new_mail)) if new_mail.count > 0 => {
                let email = service.who().unwrap_or_default().email;
                let _ = app.upgrade_in_event_loop(move |app| {
                    let whose = notifications::Whose { slot, email };
                    notifications::announce_beside(&app, service, new_mail, whose);
                });
            }
            Ok(_) | Err(Error::SessionEnded | Error::Cancelled) => {}
            Err(error) => log::warn!("the check of an account not on screen failed: {}", error.kind()),
        }
    }
    let _ = app.upgrade_in_event_loop(move |app| {
        counts::show_total(&app);
        account_panel::show_others(accounts, &app);
    });
}

#[cfg(test)]
mod tests;
