//! The account panel, from the picture at the top right: who is signed in, the plan and the space used, and what can
//! be done with the account from here. The picture shows the account's initials.

use crate::{AccountCard, App, OtherAccount, accounts as here, auth, settings};
use pm_light_core::{
    Service,
    accounts::{Accounts, Listed, Order},
};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::rc::Rc;

/// Up to two letters for the picture: the first of the first two words of the name, or the first of the address.
pub fn initials(name: &str, email: &str) -> String {
    let from_name: String =
        name.split_whitespace().filter_map(|word| word.chars().find(|c| c.is_alphanumeric())).take(2).collect();
    let letters = if from_name.is_empty() {
        email.chars().find(|c| c.is_alphanumeric()).map_or_default(String::from)
    } else {
        from_name
    };
    letters.to_uppercase()
}

/// The picture's letters, once the account's addresses are known.
pub fn dress(service: &Service, app: &App) {
    let (name, email) = first_address(service);
    app.set_account_initials(initials(&name, &email).into());
}

/// What the panel asks for with an account's slot after it.
const SWITCH: &str = "switch:";

/// So many accounts stand beside the one on screen. All pinned ones do, however many they are.
const SHOWN: usize = 5;

/// The order the person chose for the accounts that are not pinned.
pub fn order() -> Order {
    match crate::preferences::get().account_order {
        1 => Order::Name,
        2 => Order::Unread,
        _ => Order::Recent,
    }
}

pub fn unread_text(unread: u64) -> String {
    match unread {
        0 => String::new(),
        1..=999 => unread.to_string(),
        _ => "999+".to_string(),
    }
}

/// The accounts the panel lists, and those it leaves to the page of all.
fn split(listed: Vec<Listed>) -> (Vec<Listed>, Vec<Listed>) {
    let mut shown: Vec<Listed> = listed.into_iter().filter(|one| !one.open).collect();
    let pinned = shown.iter().filter(|one| one.pinned).count();
    let rest = shown.split_off(shown.len().min(pinned.max(SHOWN)));
    (shown, rest)
}

/// The accounts to switch to, with the last count of their unread mail where one is known, and what the row that
/// leads to the rest says: whether there are any, and how much unread mail is in them.
fn list(accounts: &Accounts, card: &mut AccountCard) {
    let (shown, rest) = split(accounts.list(order()));
    card.others = others(shown);
    card.more = !rest.is_empty();
    card.more_unread = unread_text(rest.iter().filter_map(|one| one.unread).fold(0, u64::saturating_add)).into();
}

fn others(shown: Vec<Listed>) -> ModelRc<OtherAccount> {
    let rows: Vec<OtherAccount> = shown
        .into_iter()
        .map(|one| OtherAccount {
            choice: format!("{SWITCH}{}", one.slot).into(),
            initials: initials(&one.name, &one.email).into(),
            name: one.name.into(),
            email: one.email.into(),
            unread: unread_text(one.unread.unwrap_or(0)).into(),
        })
        .collect();
    ModelRc::from(Rc::new(VecModel::from(rows)))
}

/// Their counts came while the panel is open.
pub fn show_others(accounts: &Accounts, app: &App) {
    if app.get_account_open() {
        let mut card = app.get_account_card();
        list(accounts, &mut card);
        app.set_account_card(card);
    }
}

fn first_address(service: &Service) -> (String, String) {
    service.who().map_or_default(|who| (who.name, who.email))
}

fn open(accounts: &'static Accounts, app: &App) {
    // Asked again while open: it is open already, and covering the mail twice would leave it covered.
    if app.get_account_open() {
        return;
    }
    let service = accounts.open();
    let (name, email) = first_address(&service);
    app.set_account_initials(initials(&name, &email).into());
    let mut card = AccountCard {
        initials: initials(&name, &email).into(),
        name: name.into(),
        email: email.into(),
        can_lock: service.lock_key().is_some(),
        ..AccountCard::default()
    };
    list(accounts, &mut card);
    app.set_account_card(card);
    // The mail's page sits above everything the toolkit draws, the panel too.
    crate::mail_view::covered(true);
    app.set_account_open(true);
    log::info!("the account panel opened");
    let weak = app.as_weak();
    tokio::spawn(async move {
        // Asked together, the user both read is fetched once.
        let (account, storage) = futures::join!(service.account(), service.storage());
        let (wording, storage) = (service.clone(), storage.ok());
        let _ = weak.upgrade_in_event_loop(move |app| {
            if !here::on_screen(&wording) {
                return;
            }
            let Ok(account) = account else {
                log::warn!("the account panel: the account did not load");
                return;
            };
            let mut card = app.get_account_card();
            let (plan, space) = settings::account_lines(&wording, &app, &account, storage.as_ref());
            card.plan = plan.into();
            card.storage = space.into();
            card.share = storage.map_or(0.0, |storage| crate::numbers::share(storage.used, storage.max));
            if !account.name.is_empty() && card.name.is_empty() {
                card.name = account.name.as_str().into();
            }
            card.loaded = true;
            app.set_account_card(card);
        });
    });
}

fn chosen(accounts: &'static Accounts, app: &App, choice: &str) {
    if app.get_account_open() {
        crate::mail_view::covered(false);
    }
    app.set_account_open(false);
    match choice {
        "settings" => settings::open(&accounts.open(), app, "overview"),
        "all" => settings::open(&accounts.open(), app, "accounts"),
        "lock" => {
            if accounts.lock() {
                auth::locked(accounts, app);
            }
        }
        "sign-out" => auth::ask_to_sign_out(&accounts.open(), app),
        "add" => here::switching::add(accounts, app),
        _ => {
            if let Some(slot) = choice.strip_prefix(SWITCH) {
                here::switching::to(accounts, app, slot.to_string());
            }
        }
    }
}

pub fn connect(accounts: &'static Accounts, app: &App) {
    let weak = app.as_weak();
    app.on_account_requested(move || {
        if let Some(app) = weak.upgrade() {
            open(accounts, &app);
        }
    });
    let weak = app.as_weak();
    app.on_account_chosen(move |choice| {
        if let Some(app) = weak.upgrade() {
            chosen(accounts, &app, &choice);
        }
    });
}

#[cfg(test)]
mod tests;
