//! The accounts of a long run. One is on screen and the others rest beside it, asked only for their unread mail; now and
//! then one of them takes the window (`Action::Account`). Looked at here: that no account is lost, that one at rest is
//! asked for no more and no less than that, and that no mail of one account is listed in another.

use crate::{App, accounts};
use pm_light_core::{
    Service,
    request_log::{RequestLog, RequestSummary},
};
use slint::Model;
use std::{
    collections::HashMap,
    fmt::Write as _,
    sync::Arc,
    time::{Duration, Instant},
};

/// Rows looked at before each action: those a person sees first.
const ROWS: usize = 50;
/// Left alone this long after it gave the window up, an account has nothing more on its way to Proton.
const SETTLED: Duration = Duration::from_secs(60);

/// An account at rest at the turn of a minute.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Resting {
    slot: String,
    asked: usize,
    /// How long another account has been on screen.
    for_long: Duration,
}

pub struct AccountsWatch {
    logs: HashMap<String, Arc<RequestLog>>,
    /// The accounts signed in when the run began.
    at_start: usize,
    on_screen: String,
    since: Instant,
    switches: u64,
    /// Which account each mail listed belongs to: Proton gives no two the same id.
    owners: HashMap<String, String>,
    strays: u64,
    before: Vec<Resting>,
    minutes: u64,
    asked: usize,
    most: usize,
}

impl AccountsWatch {
    pub fn start() -> Self {
        let all = accounts::kept().map_or_default(pm_light_core::accounts::Accounts::all);
        let on_screen = all.first().map_or_default(|(slot, _)| slot.clone());
        log::info!("the long run: {} accounts", all.len());
        let logs = all.into_iter().map(|(slot, service)| (slot, service.record_requests())).collect();
        Self::of(logs, on_screen)
    }

    fn of(logs: HashMap<String, Arc<RequestLog>>, on_screen: String) -> Self {
        Self {
            at_start: logs.len(),
            logs,
            on_screen,
            since: Instant::now(),
            switches: 0,
            owners: HashMap::new(),
            strays: 0,
            before: Vec::new(),
            minutes: 0,
            asked: 0,
            most: 0,
        }
    }

    /// Before each action: which account is on screen, and whose mail is listed.
    pub fn look(&mut self, app: &App) {
        let Some(slot) = slot_on_screen() else { return };
        let rows = app.get_rows();
        let ids = (0..rows.row_count().min(ROWS)).filter_map(|at| rows.row_data(at)).map(|row| row.id.to_string());
        self.seen(slot, ids);
    }

    fn seen(&mut self, slot: String, ids: impl Iterator<Item = String>) {
        if self.on_screen != slot {
            self.on_screen = slot;
            self.since = Instant::now();
            self.switches += 1;
        }
        let mut strays = 0;
        for id in ids {
            if *self.owners.entry(id).or_insert_with(|| self.on_screen.clone()) != self.on_screen {
                strays += 1;
            }
        }
        if strays > 0 {
            self.strays += strays;
            log::error!("the long run: {strays} mails of another account are listed");
        }
    }

    pub fn minute(&mut self) {
        self.minute_with(slot_on_screen());
    }

    /// Another account may have taken the window after the last look, with no action since: its opening is not a rest.
    fn minute_with(&mut self, on_screen: Option<String>) {
        if let Some(slot) = on_screen {
            self.seen(slot, std::iter::empty());
        }
        let for_long = self.since.elapsed();
        let resting = self.logs.iter().filter(|(slot, _)| **slot != self.on_screen);
        let now = resting
            .map(|(slot, log)| Resting { slot: slot.clone(), asked: log.summary().total, for_long })
            .collect::<Vec<_>>();
        self.compare(now);
    }

    /// A minute counts for an account that was at rest, with nothing on its way, from its beginning to its end.
    fn compare(&mut self, now: Vec<Resting>) {
        for one in &now {
            let before = self.before.iter().find(|before| before.slot == one.slot && before.for_long >= SETTLED);
            if let Some(before) = before.filter(|before| one.for_long > before.for_long) {
                let asked = one.asked.saturating_sub(before.asked);
                self.minutes += 1;
                self.asked += asked;
                self.most = self.most.max(asked);
            }
        }
        self.before = now;
    }

    pub fn requests(&self) -> RequestSummary {
        RequestSummary::of_all(self.logs.values().map(|log| log.summary()))
    }

    pub fn report(&self) -> String {
        let kept = accounts::kept()
            .map_or(0, |accounts| accounts.all().iter().filter(|(slot, _)| self.logs.contains_key(slot)).count());
        self.report_with(kept)
    }

    fn report_with(&self, kept: usize) -> String {
        let mut text = String::new();
        let _ = writeln!(text, "accounts={}\naccounts at the end={kept}", self.at_start);
        let _ = writeln!(text, "account switches={}\nmails of another account={}", self.switches, self.strays);
        let _ = writeln!(text, "minutes at rest={}\nasked at rest={}", self.minutes, self.asked);
        let _ = writeln!(text, "most at rest in a minute={}", self.most);
        text
    }
}

fn slot_on_screen() -> Option<String> {
    accounts::kept()?.all().into_iter().next().map(|(slot, _)| slot)
}

/// The account on screen now: another may have taken the window since the run began.
pub fn on_screen(first: &Arc<Service>) -> Arc<Service> {
    accounts::current().unwrap_or_else(|| first.clone())
}

/// One of the accounts at rest takes the window, as its row in the panel does it.
pub fn switch(app: &App, pick: u64) {
    let Some(accounts) = accounts::kept() else { return };
    let resting = accounts.resting();
    let count = u64::try_from(resting.len()).unwrap_or(0);
    let at = usize::try_from(pick.checked_rem(count).unwrap_or(0)).unwrap_or(0);
    if let Some((slot, _)) = resting.into_iter().nth(at) {
        accounts::switching::to(accounts, app, slot);
    }
}

/// A real click may have asked to add an account: the run would then drive an empty sign-in screen to its end.
pub fn leave_the_sign_in(app: &App) {
    if let Some(accounts) = accounts::kept().filter(|accounts| accounts.is_adding()) {
        accounts::switching::back(accounts, app);
    }
}

#[cfg(test)]
mod tests;
