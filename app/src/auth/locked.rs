//! The app locked: what was on screen goes, and nothing opens over the lock until the app password is typed.

use super::{Auth, STEP_LOCKED, clear_mailbox, show_step};
use crate::{App, accounts, session};
use pm_light_core::{Service, accounts::Accounts};
use slint::ComponentHandle;
use std::sync::Arc;

/// The app locked itself, and stays so until it is opened again.
pub fn locked(accounts: &Accounts, app: &App) {
    clear_mailbox(app);
    // Locked while an account was being added, the one before it is back.
    accounts::switching::follow(&accounts.open(), app);
    show(&accounts.open(), app);
}

pub(super) fn show(service: &Arc<Service>, app: &App) {
    show_step(app, STEP_LOCKED);
    let auth = app.global::<Auth>();
    auth.set_touch_id(session::touch_id::available() && session::has_unlock_key());
    auth.set_frozen(i32::try_from(service.unlock_wait()).unwrap_or(i32::MAX));
}

/// Whether the lock is on screen, asked by whatever a menu, a key or the command palette would open: the settings came
/// over the lock, where anyone could turn the lock itself off.
pub fn refuses(app: &App, what: &str) -> bool {
    let locked = app.global::<Auth>().get_step() == STEP_LOCKED;
    if locked {
        log::info!("{what}: not while the app is locked");
    }
    locked
}

#[cfg(test)]
mod tests;
