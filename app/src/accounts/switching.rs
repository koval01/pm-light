//! Another account takes the window: the letter being written is kept first, then nothing of the mailbox that was there
//! stays, and the other is opened as at a start.

use super::{ACCOUNTS, on_screen};
use crate::{App, account_panel, actions, auth, composer, counts, toasts, undo_send};
use pm_light_core::{Service, accounts::Accounts, client::Ending};
use slint::{ComponentHandle, Weak};
use std::sync::Arc;

/// `change` puts another account in the open one's place, and says whether it did.
fn leave(accounts: &'static Accounts, app: &App, change: impl FnOnce() -> bool + Send + 'static) {
    let (left, weak) = (accounts.open(), app.as_weak());
    composer::leaving::put_away(&left.clone(), move || {
        // Asked for twice, or the account ended while its letter was being kept.
        let Some(app) = weak.upgrade().filter(|_| on_screen(&left)) else { return };
        if change() {
            show(accounts, &app);
        } else {
            log::warn!("another account could not be opened");
            actions::toast(toasts::FAILED);
        }
    });
}

/// From a notification: the account it was about, which may have ended since.
pub fn to_announced(accounts: &'static Accounts, app: &App, slot: String) {
    crate::bring_back::bring_back(app);
    if accounts.resting().iter().any(|(known, _)| *known == slot) {
        to(accounts, app, slot);
    }
}

pub fn to(accounts: &'static Accounts, app: &App, slot: String) {
    log::info!("another account is opened");
    leave(accounts, app, move || accounts.switch_to(&slot).is_some());
}

pub fn add(accounts: &'static Accounts, app: &App) {
    // Said before the letter being written is put away for nothing.
    if accounts.is_full() {
        actions::toast(toasts::ACCOUNTS_FULL);
        return;
    }
    log::info!("an account is being added");
    leave(accounts, app, || accounts.add().is_some());
}

/// From the sign-in screen to an account that is signed in: the one before, or the next one there is.
pub fn back(accounts: &'static Accounts, app: &App) {
    log::info!("back from signing in to another account");
    leave(accounts, app, || {
        accounts.stop_adding().is_some()
            || accounts.resting().last().is_some_and(|(slot, _)| accounts.switch_to(slot).is_some())
    });
}

/// The account that has just taken the window, from its first screen on.
fn show(accounts: &Accounts, app: &App) {
    let service = accounts.open();
    auth::clear_mailbox(app);
    undo_send::forget(app);
    follow(&service, app);
    account_panel::dress(&service, app);
    auth::begin_again(app);
    auth::start(&service, &app.as_weak());
}

/// The mailbox lives in the core, and every change of it is drawn here.
pub fn follow(service: &Arc<Service>, app: &App) {
    let (views, weak) = (Arc::downgrade(service), app.as_weak());
    service.on_view(Box::new(move |update| {
        if let Some(service) = views.upgrade().filter(on_screen) {
            crate::view::publish(&service, &weak, update);
        }
    }));
    let weak = app.as_weak();
    service.on_stage(Box::new(move |stage| crate::view::show_stage(&weak, stage)));
}

/// The session of an account ended, wherever it was. The next account takes the window if the one there went.
pub fn ended(app: &Weak<App>, slot: String, ending: Ending) {
    let _ = app.upgrade_in_event_loop(move |app| {
        let Some(accounts) = ACCOUNTS.get() else { return };
        let was_open = accounts.is_open(&slot);
        let next = accounts.ended(&slot);
        if !was_open {
            log::info!("an account that was not on screen ended");
            crate::settings::accounts_page::ended(&app, &slot);
            counts::show_total(&app);
            if ending == Ending::Refused {
                actions::toast(toasts::ACCOUNT_ENDED);
            }
        } else if next.is_some() {
            log::info!("the account on screen ended, and the next one is opened");
            show(accounts, &app);
            if ending == Ending::Refused {
                actions::toast(toasts::ACCOUNT_ENDED);
            }
        } else {
            auth::session_ended(&app, ending, accounts.resting().is_empty());
        }
    });
}
