//! The accounts of this computer, as the app makes them: each with its entry in the keychain, its folder of mail and the
//! same way to Proton. What the window does when another takes it is in `switching`.

pub mod beside;
pub mod switching;

use crate::{App, account_check, guard, session};
use pm_light_core::{
    PROTON_API, Result, Service,
    accounts::{Accounts, Order},
    client::Way,
    service::LockState,
};
use slint::{ComponentHandle, Weak};
use std::sync::{Arc, OnceLock};

static ACCOUNTS: OnceLock<Accounts> = OnceLock::new();
/// Chosen once for each start, and taken by every account, those added later too.
static WAY: OnceLock<Way> = OnceLock::new();

/// The accounts kept here. No way to Proton yet: `tor_link::begin` chooses it, Tor or not, before anything goes out.
pub fn begin(app: &App) -> &'static Accounts {
    let weak = app.as_weak();
    ACCOUNTS.get_or_init(|| Accounts::new(session::account_list(), Box::new(move |slot| make(slot, &weak))))
}

fn make(slot: &str, app: &Weak<App>) -> Arc<Service> {
    let (app, ended) = (app.clone(), slot.to_string());
    let service = Service::undecided(
        PROTON_API,
        session::keychain(slot),
        Box::new(move |ending| switching::ended(&app, ended.clone(), ending)),
    );
    // The account check borrows the session: a refresh would rotate the tokens of whoever saved it.
    if account_check::asked() {
        service.forbid_token_refresh();
        service.forbid_changes();
    }
    guard::use_mail_store(slot, &service);
    if let Some(Err(error)) = WAY.get().map(|way| service.choose_way(way)) {
        log::error!("the way to Proton was not set for an account: {}", error.kind());
    }
    service
}

pub fn choose_way(way: Way) -> Result<()> {
    let way = WAY.get_or_init(|| way);
    ACCOUNTS.get().map_or(Ok(()), |accounts| accounts.all().iter().try_for_each(|(_, service)| service.choose_way(way)))
}

/// The accounts, once there are any to speak of.
pub fn kept() -> Option<&'static Accounts> {
    ACCOUNTS.get()
}

/// The account on screen.
pub fn current() -> Option<Arc<Service>> {
    ACCOUNTS.get().map(Accounts::open)
}

/// The address of the account on screen with its slot, where there are others to tell it from.
pub fn told_apart() -> Option<crate::notifications::Whose> {
    let open = ACCOUNTS.get().filter(|_| another())?.list(Order::Recent).into_iter().find(|one| one.open)?;
    Some(crate::notifications::Whose { slot: open.slot, email: open.email })
}

/// A notification was pressed: the window comes forward with the account it was about.
pub fn open_announced(app: &Weak<App>, slot: String) {
    let _ = app.upgrade_in_event_loop(move |app| {
        if let Some(accounts) = ACCOUNTS.get() {
            switching::to_announced(accounts, &app, slot);
        }
    });
}

/// Unread in the inboxes of the accounts that are not on screen.
pub fn unread_beside() -> u64 {
    ACCOUNTS.get().map_or(0, Accounts::unread_beside)
}

/// Whether there is an account beside the one on screen.
pub fn another() -> bool {
    ACCOUNTS.get().is_some_and(|accounts| !accounts.resting().is_empty())
}

/// Whether what `service` answered may be drawn: another account may have taken the window while it was asked.
pub fn on_screen(service: &Arc<Service>) -> bool {
    current().is_some_and(|open| Arc::ptr_eq(&open, service))
}

/// The account on screen is open: if it was being added it is kept from now on, and the others take up what is kept
/// for them. On a worker, for the keychain may take its time.
pub fn opened(app: Weak<App>) {
    let Some(accounts) = ACCOUNTS.get() else { return };
    tokio::spawn(async move {
        if accounts.is_adding() {
            log::info!("another account was added");
            accounts.signed_in().await;
        }
        let _ = tokio::task::spawn_blocking(|| accounts.take_up_others()).await;
        beside::check(accounts, app).await;
    });
}

/// The app password changed on `changed`, which left `lock`, and holds for all.
pub async fn share_lock(changed: Arc<Service>, lock: LockState) {
    let share = move || ACCOUNTS.get().map(|accounts| accounts.share_lock(&changed, &lock));
    let _ = tokio::task::spawn_blocking(share).await;
}

/// After the choice whether mail is kept on disk: it holds for every account.
pub fn use_mail_stores() {
    let Some(accounts) = ACCOUNTS.get() else { return };
    for (slot, service) in accounts.all() {
        guard::use_mail_store(&slot, &service);
    }
}
