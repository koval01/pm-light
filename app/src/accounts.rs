//! The accounts of this computer, as the app makes them: each with its entry in the keychain and its folder of mail.

use crate::{App, account_check, auth, guard, session};
use proton_core::{PROTON_API, Service, accounts::Accounts};
use slint::{ComponentHandle, Weak};
use std::sync::{Arc, OnceLock};

static ACCOUNTS: OnceLock<Accounts> = OnceLock::new();

/// The account on screen. No way to Proton yet: `tor_link::begin` chooses it, Tor or not, before anything goes out.
pub fn begin(app: &App) -> Arc<Service> {
    let weak = app.as_weak();
    let accounts =
        ACCOUNTS.get_or_init(|| Accounts::new(session::account_list(), Box::new(move |slot| make(slot, &weak))));
    accounts.open()
}

fn make(slot: &str, app: &Weak<App>) -> Arc<Service> {
    let ended = app.clone();
    let service = Service::undecided(
        PROTON_API,
        session::keychain(slot),
        Box::new(move |ending| auth::session_ended(&ended, ending)),
    );
    // The account check borrows the session: a refresh would rotate the tokens of whoever saved it.
    if account_check::asked() {
        service.forbid_token_refresh();
        service.forbid_changes();
    }
    guard::use_mail_store(slot, &service);
    service
}

/// After the choice whether mail is kept on disk: it holds for every account.
pub fn use_mail_stores() {
    let Some(accounts) = ACCOUNTS.get() else { return };
    for (slot, service) in accounts.all() {
        guard::use_mail_store(&slot, &service);
    }
}
