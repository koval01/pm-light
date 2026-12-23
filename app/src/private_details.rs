//! Which private details stay covered on screen until pointed at. Asked once, after the mailbox opened, and changed
//! in the settings later. It is for a screen others can see: nothing here keeps a detail from the person.

use crate::{
    App,
    preferences::{self, Preferences},
    settings::rows::{SettingsRow, note, switch},
};
use slint::{ComponentHandle, Timer};
use std::time::Duration;

/// Long enough for the first folder to be drawn under the question.
const AFTER_THE_MAILBOX: Duration = Duration::from_millis(900);
const SWITCH: &str = "cover:";

/// A kind of detail with a switch of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Private {
    Accounts,
    /// The IP address, the place and the device of a sign-in.
    SignIns,
    Recovery,
    Payment,
}

impl Private {
    const ALL: [Self; 4] = [Self::Accounts, Self::SignIns, Self::Recovery, Self::Payment];
    /// Shown to someone who does not want them covered. The others are looked at seldom, and stay covered until
    /// their own switch is turned off.
    const EVERYDAY: [Self; 2] = [Self::Accounts, Self::SignIns];

    const fn id(self) -> &'static str {
        match self {
            Self::Accounts => "accounts",
            Self::SignIns => "signIns",
            Self::Recovery => "recovery",
            Self::Payment => "payment",
        }
    }

    const fn title(self) -> &'static str {
        match self {
            Self::Accounts => "privacy.coverAccounts",
            Self::SignIns => "privacy.coverSignIns",
            Self::Recovery => "privacy.coverRecovery",
            Self::Payment => "privacy.coverPayment",
        }
    }
}

fn ids(kinds: &[Private]) -> Vec<String> {
    kinds.iter().map(|kind| kind.id().to_string()).collect()
}

/// What a first start shows before the question is answered.
pub fn shown_at_first() -> Vec<String> {
    ids(&Private::EVERYDAY)
}

/// Covered unless named as shown. A file from before the question has no names, only one switch for everything.
fn covers(preferences: &Preferences, kind: Private) -> bool {
    preferences
        .shown_private
        .as_ref()
        .map_or(preferences.hide_private, |shown| !shown.iter().any(|shown| shown == kind.id()))
}

/// Whether this kind is covered now.
pub fn covered(kind: Private) -> bool {
    covers(&preferences::get(), kind)
}

/// Someone who had turned the covering off already gave their answer.
const fn waits(preferences: &Preferences) -> bool {
    !preferences.cover_asked && preferences.hide_private
}

/// The answer to the question: everything covered, or what is seen every day shown.
fn answer(preferences: &mut Preferences, cover: bool) {
    preferences.shown_private = Some(if cover { Vec::new() } else { shown_at_first() });
    preferences.cover_asked = true;
}

/// One switch of the settings. False when `id` is not one of these.
fn set(preferences: &mut Preferences, id: &str, cover: bool) -> bool {
    let Some(turned) = id.strip_prefix(SWITCH).and_then(|id| Private::ALL.into_iter().find(|kind| kind.id() == id))
    else {
        return false;
    };
    let shown: Vec<Private> = Private::ALL
        .into_iter()
        .filter(|kind| if *kind == turned { !cover } else { !covers(preferences, *kind) })
        .collect();
    preferences.shown_private = Some(ids(&shown));
    preferences.cover_asked = true;
    true
}

/// The switches of the settings, one for each kind.
pub fn switches(say: impl Fn(&str) -> String) -> Vec<SettingsRow> {
    let chosen = preferences::get();
    let mut rows = vec![note(&say("privacy.coverAbout"))];
    rows.extend(Private::ALL.into_iter().map(|kind| {
        let hint = if kind == Private::SignIns { say("privacy.coverSignInsHint") } else { String::new() };
        switch(&format!("{SWITCH}{}", kind.id()), &say(kind.title()), &hint, covers(&chosen, kind))
    }));
    rows
}

/// A switch of the settings was turned.
pub fn turned(app: &App, id: &str, cover: bool) {
    let mut known = false;
    preferences::change(|preferences| known = set(preferences, id, cover));
    if !known {
        log::warn!("a switch of private details that is not known");
        return;
    }
    log::info!("a kind of private details: {}", if cover { "covered" } else { "shown" });
    crate::look::dress(&app.global::<crate::Theme>());
}

/// After the mailbox opened, the tour ended or the list's style was chosen: the question, if it still waits.
pub fn offer(app: &App) {
    let weak = app.as_weak();
    Timer::single_shot(AFTER_THE_MAILBOX, move || {
        let Some(app) = weak.upgrade() else { return };
        let chosen = preferences::get();
        // One question at a time: the tour and the list's style come first, and each calls this when it is done.
        if !waits(&chosen) || chosen.tour_pending || chosen.list_pages.is_none() || app.get_tour_step() > 0 {
            return;
        }
        let question = app.global::<crate::Covering>();
        if question.get_asking() {
            return;
        }
        // The mail's page sits above everything the toolkit draws: out of sight while the question is on.
        crate::mail_view::covered(true);
        question.set_asking(true);
        log::info!("whether private details are covered was asked");
    });
}

pub fn connect(app: &App) {
    let weak = app.as_weak();
    app.global::<crate::Covering>().on_answered(move |choice| {
        let Some(app) = weak.upgrade() else { return };
        app.global::<crate::Covering>().set_asking(false);
        crate::mail_view::covered(false);
        preferences::change(|preferences| match choice {
            0 => answer(preferences, false),
            1 => answer(preferences, true),
            // Left with Escape: everything stays as it is, and the question does not come again.
            _ => preferences.cover_asked = true,
        });
        crate::look::dress(&app.global::<crate::Theme>());
        log::info!("private details: answered with choice {choice}");
    });
}

#[cfg(test)]
mod tests;
