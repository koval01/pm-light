//! Every account signed in here: found by name or address, pinned, put in order, opened, and signed out, one or several
//! at once, without opening each first.

use super::{
    Ctx,
    rows::{SettingsRow, button, entry, field, note, plain, section, segmented},
};
use crate::{
    Settings, SettingsSection, account_panel, accounts, actions, auth, preferences,
    private_details::{Private, covered},
};
use parking_lot::Mutex;
use pm_light_core::accounts::{Listed, Move};
use slint::{ComponentHandle, Model as _, ModelRc};

const SEARCH: &str = "accounts-search";
const ORDER: &str = "accounts-order";
const LIST: &str = "accounts-list";
const ACTIONS: &str = "accounts-actions";
const OUT: &str = "accounts-out";
const ACCOUNT: &str = "account:";
/// The kind of its rows, drawn by `account_row.slint`.
const KIND: i32 = 19;
const OPEN: i32 = 0;
const CHOOSE: i32 = 1;
const PIN: i32 = 2;
const UP: i32 = 3;
const DOWN: i32 = 4;
const SIGN_OUT: i32 = 5;
/// The question before signing out names so many, or it would be taller than the screen.
const NAMED: usize = 8;

/// The slots chosen for signing out. Forgotten when the page is opened.
static CHOSEN: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn listed() -> Vec<Listed> {
    accounts::kept().map_or_default(|accounts| accounts.list(account_panel::order()))
}

fn found(listed: Vec<Listed>, wanted: &str) -> Vec<Listed> {
    let wanted = wanted.trim().to_lowercase();
    let holds = |text: &str| text.to_lowercase().contains(&wanted);
    listed.into_iter().filter(|one| holds(&one.name) || holds(&one.email)).collect()
}

fn row(one: &Listed, chosen: bool) -> SettingsRow {
    SettingsRow {
        kind: KIND,
        tag: account_panel::initials(&one.name, &one.email).into(),
        value: account_panel::unread_text(one.unread.unwrap_or(0)).into(),
        hidden_detail: covered(Private::Accounts),
        on: chosen,
        selected: i32::from(one.open),
        // Drawn with its pin set.
        ghost: one.pinned,
        ..entry(&format!("{ACCOUNT}{}", one.slot), &one.name, &one.email)
    }
}

fn list_rows(ctx: &Ctx) -> Vec<SettingsRow> {
    let chosen = CHOSEN.lock().clone();
    let mut rows: Vec<SettingsRow> =
        found(listed(), &ctx.text(SEARCH)).iter().map(|one| row(one, chosen.contains(&one.slot))).collect();
    if rows.is_empty() {
        rows.push(note(&ctx.say("accounts.none")));
    }
    rows
}

fn action_rows(ctx: &Ctx) -> Vec<SettingsRow> {
    let count = CHOSEN.lock().len();
    let text = ctx.say_with("accounts.out", &[("count", &count.to_string())]);
    vec![SettingsRow { second: ctx.say("accounts.add").into(), ..button(OUT, &text, count > 0) }]
}

/// The order now chosen, lit where it stands: the field beside it keeps its text and the keyboard.
fn light(sections: &ModelRc<SettingsSection>, order: i32) {
    for section in sections.iter() {
        for (index, row) in section.rows.iter().enumerate().filter(|(_, row)| row.id == ORDER) {
            section.rows.set_row_data(index, SettingsRow { selected: order, ..row });
        }
    }
}

/// The rows alone: the field that is searched in keeps its text and the keyboard.
fn redraw(ctx: &Ctx) {
    ctx.replace(LIST, list_rows(ctx));
    ctx.replace(ACTIONS, action_rows(ctx));
}

pub fn page(ctx: &Ctx) {
    CHOSEN.lock().clear();
    let orders = ["accounts.recent", "accounts.byName", "accounts.unreadFirst"].map(|key| ctx.say(key)).to_vec();
    let order = usize::from(preferences::get().account_order);
    ctx.show(vec![
        plain(vec![
            note(&ctx.say("accounts.about")),
            segmented(ORDER, &ctx.say("accounts.order"), orders, order),
            SettingsRow { detail: ctx.say("accounts.search").into(), ..field(SEARCH, "", "") },
        ]),
        // Above the list, which may be long.
        section(ACTIONS, "", "", action_rows(ctx)),
        section(LIST, "", "", list_rows(ctx)),
    ]);
}

pub fn typed(ctx: &Ctx, id: &str) {
    if id == SEARCH {
        ctx.replace(LIST, list_rows(ctx));
    }
}

/// An account that was not on screen ended: its row goes, if the page is open.
pub fn ended(app: &crate::App, slot: &str) {
    CHOSEN.lock().retain(|chosen| chosen != slot);
    let settings = app.global::<Settings>();
    if let Some(open) = accounts::current().filter(|_| settings.get_open() && settings.get_tab() == "accounts") {
        redraw(&Ctx { service: open, app: app.as_weak() });
    }
}

/// The accounts as the question names them, with their addresses unless those are covered on screen.
fn named(leaving: &[Listed], cover: bool, more: impl Fn(usize) -> String) -> String {
    let mut lines: Vec<String> = leaving
        .iter()
        .take(NAMED)
        .map(|one| match (one.name.is_empty(), cover) {
            (false, true) => one.name.clone(),
            (false, false) => format!("{} ({})", one.name, one.email),
            (true, _) => one.email.clone(),
        })
        .collect();
    if let Some(rest) = leaving.len().checked_sub(NAMED).filter(|rest| *rest > 0) {
        lines.push(more(rest));
    }
    lines.join("\n")
}

fn sign_out(ctx: &Ctx, slots: &[String]) {
    let (Some(app), Some(accounts)) = (ctx.app.upgrade(), accounts::kept()) else { return };
    let leaving: Vec<Listed> = listed().into_iter().filter(|one| slots.contains(&one.slot)).collect();
    if leaving.is_empty() {
        return;
    }
    let names = named(&leaving, covered(Private::Accounts), |rest| {
        ctx.say_with("accounts.more", &[("count", &rest.to_string())])
    });
    let text = format!("{names}\n\n{}", ctx.say("accounts.outText"));
    let yes = app.global::<crate::Auth>().get_word_sign_out();
    if actions::confirmed(&ctx.say("accounts.outTitle"), &text, &yes, &ctx.say("common.cancel")) {
        auth::sign_out_of(accounts, leaving.into_iter().map(|one| one.slot).collect());
    }
}

fn choose(slot: &str) {
    let mut chosen = CHOSEN.lock();
    let before = chosen.len();
    chosen.retain(|known| known != slot);
    if chosen.len() == before {
        chosen.push(slot.to_string());
    }
}

fn row_heard(ctx: &Ctx, slot: &str, part: i32) {
    let (Some(app), Some(accounts)) = (ctx.app.upgrade(), accounts::kept()) else { return };
    match part {
        OPEN if accounts.is_open(slot) => super::close_for(ctx),
        OPEN => accounts::switching::to(accounts, &app, slot.to_string()),
        CHOOSE => choose(slot),
        PIN => {
            let pinned = accounts.list(account_panel::order()).iter().any(|one| one.slot == slot && one.pinned);
            accounts.pin(slot, !pinned);
        }
        UP => accounts.move_pinned(slot, Move::Up),
        DOWN => accounts.move_pinned(slot, Move::Down),
        SIGN_OUT => sign_out(ctx, &[slot.to_string()]),
        _ => {}
    }
    if [CHOOSE, PIN, UP, DOWN].contains(&part) {
        redraw(ctx);
    }
}

pub fn heard(ctx: &Ctx, id: &str, part: i32, value: i32) {
    match id {
        ORDER => {
            preferences::change(|preferences| preferences.account_order = u8::try_from(value).unwrap_or(0));
            log::info!("the accounts are listed in order {value}");
            ctx.replace(LIST, list_rows(ctx));
            if let Some(app) = ctx.app.upgrade() {
                light(&app.global::<Settings>().get_sections(), value);
            }
        }
        OUT if part == 0 => {
            let chosen = CHOSEN.lock().clone();
            sign_out(ctx, &chosen);
        }
        OUT => {
            if let (Some(app), Some(accounts)) = (ctx.app.upgrade(), accounts::kept()) {
                accounts::switching::add(accounts, &app);
            }
        }
        _ => {
            if let Some(slot) = id.strip_prefix(ACCOUNT) {
                row_heard(ctx, slot, part);
            }
        }
    }
}

#[cfg(test)]
mod tests;
