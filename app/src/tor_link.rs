//! Tor as the app uses it: asked about at the first start, chosen once for each start, and shown at the foot of the
//! sidebar and on the splash.
//!
//! Nothing goes to Proton before the way is chosen. With Tor on, sign-in begins at once and its first request waits
//! for Tor; if Tor cannot start, the app stays offline and says so, and never reaches Proton another way.
//!
//! The question comes back from the sign-in screen, for someone who answered no and then finds their network blocks
//! the DNS server or Proton, or the other way round: it shows the way this start took, and as a way is chosen once for
//! each start, another starts the app again.

use crate::{App, Auth, accounts::choose_way, actions, auth, guard, preferences, settings};
use pm_light_core::{
    Service,
    accounts::Accounts,
    client::Way,
    tor::{Hop, Route, Tor, TorState, TorStatus},
};
use slint::{ComponentHandle, Weak};
use std::sync::{
    Arc, OnceLock,
    atomic::{AtomicBool, Ordering},
};

/// What the window draws of Tor's state.
pub const SHOWN_OFF: i32 = 0;
pub const SHOWN_STARTING: i32 = 1;
pub const SHOWN_READY: i32 = 2;
pub const SHOWN_FAILED: i32 = 3;

static TOR: OnceLock<Arc<Tor>> = OnceLock::new();

/// Tor, when this start goes through it and it has started.
pub fn tor() -> Option<Arc<Tor>> {
    TOR.get().cloned()
}

/// Whether this start goes through Tor at all, started or not.
pub fn chosen() -> bool {
    preferences::get().tor.is_some_and(|choice| choice.on)
}

/// Before anything goes out: the question, or straight on along the way chosen before.
///
/// The question comes whenever Tor has never been asked about, and not only at an app's very first start: someone
/// who used a version without Tor is told about it, and offered it, the first time a version with Tor starts.
pub fn begin(accounts: &'static Accounts, app: &App) {
    let weak = app.as_weak();
    app.on_answer_tor(move |on, onion| {
        let route = if onion { Route::Onion } else { Route::Exit };
        let choice = preferences::TorChoice { on, route };
        log::info!("the question about Tor: {}", if on { "on" } else { "off" });
        if let Some(app) = weak.upgrade() {
            app.set_asking_tor(false);
        }
        let now = preferences::get().tor.unwrap_or_default();
        match answered(WAY_CHOSEN.load(Ordering::Relaxed), now, choice) {
            Answer::Go => {
                preferences::change(|preferences| preferences.tor = Some(choice));
                go(accounts, &weak, choice);
            }
            Answer::StartAgain => {
                preferences::change(|preferences| preferences.tor = Some(choice));
                log::info!("Tor chosen before signing in: the app starts again through it");
                guard::relaunch();
            }
            Answer::Leave => {
                if let Some(app) = weak.upgrade() {
                    ask_to_leave(&app);
                }
            }
            Answer::Keep => {}
        }
    });
    let weak = app.as_weak();
    app.global::<Auth>().on_tor_requested(move || {
        log::info!("the question about Tor asked again before signing in");
        if let Some(app) = weak.upgrade() {
            ask(&app);
        }
    });
    if let Some(choice) = preferences::get().tor {
        go(accounts, &app.as_weak(), choice);
    } else if crate::account_check::asked() {
        // A check run by a machine: straight to Proton unless its long run asks for Tor, and nothing kept as the
        // person's answer.
        go(
            accounts,
            &app.as_weak(),
            preferences::TorChoice { on: crate::soak::through_tor(), route: Route::default() },
        );
    } else {
        log::info!("Tor has not been asked about yet");
        ask(app);
    }
}

/// The question, showing the way chosen before. Tor and Proton's onion site stand chosen when nothing was.
fn ask(app: &App) {
    let (way, route) = shown(preferences::get().tor);
    app.set_tor_way(way);
    app.set_tor_route(route);
    app.set_asking_tor(true);
}

/// The way and the route as `tor_question.slint` counts them.
fn shown(before: Option<preferences::TorChoice>) -> (i32, i32) {
    before.map_or((0, 0), |choice| (i32::from(!choice.on), i32::from(choice.route == Route::Exit)))
}

/// Whether this start has taken its way to Proton: from then on, only a new start takes another.
static WAY_CHOSEN: AtomicBool = AtomicBool::new(false);

/// What an answer to the question does.
#[derive(Debug, PartialEq, Eq)]
enum Answer {
    /// The first answer of this start: the way it goes.
    Go,
    /// Tor, or another route through it, asked for after this start went another way: kept, and the app started again.
    StartAgain,
    /// Directly, while this start goes through Tor: after a warning, as from the waiting screen.
    Leave,
    /// The way this start already goes: nothing changes.
    Keep,
}

fn answered(way_chosen: bool, now: preferences::TorChoice, choice: preferences::TorChoice) -> Answer {
    if !way_chosen {
        Answer::Go
    } else if choice.on {
        if choice == now { Answer::Keep } else { Answer::StartAgain }
    } else if now.on {
        Answer::Leave
    } else {
        Answer::Keep
    }
}

fn go(accounts: &'static Accounts, app: &Weak<App>, choice: preferences::TorChoice) {
    WAY_CHOSEN.store(true, Ordering::Relaxed);
    if !choice.on {
        if let Err(error) = choose_way(Way::Direct(crate::dns_window::chosen())) {
            log::error!("the way to Proton was not set: {}", error.kind());
        }
        show(app, SHOWN_OFF, "");
        auth::start(&accounts.open(), app);
        return;
    }
    show(app, SHOWN_STARTING, &line(&TorStatus::default(), &words(app)));
    let app = app.clone();
    tokio::spawn(async move {
        let Some(folder) = guard::tor_dir() else {
            log::error!("Tor has no folder to keep its state in");
            show(&app, SHOWN_FAILED, &words(&app).failed);
            return;
        };
        let tor = match Tor::start(&folder).await {
            Ok(tor) => tor,
            Err(error) => {
                log::error!("Tor could not start: {}", error.kind());
                show(&app, SHOWN_FAILED, &words(&app).failed);
                return;
            }
        };
        let _ = TOR.set(tor.clone());
        let watching = app.clone();
        tor.on_status(Box::new(move |status| {
            let status = status.clone();
            let _ = watching.upgrade_in_event_loop(move |window| {
                let shown = match status.state {
                    TorState::Starting => SHOWN_STARTING,
                    TorState::Ready => SHOWN_READY,
                    TorState::Failed => SHOWN_FAILED,
                };
                window.set_tor_state(shown);
                window.set_tor_text(line(&status, &words_of(&window)).into());
                settings::tor_changed(&accounts.open(), &window);
            });
        }));
        match choose_way(Way::Tor { tor, route: choice.route }) {
            Ok(()) => auth::start(&accounts.open(), &app),
            Err(error) => log::error!("the way through Tor was not set: {}", error.kind()),
        }
    });
}

fn show(app: &Weak<App>, state: i32, text: &str) {
    let text = text.to_string();
    let _ = app.upgrade_in_event_loop(move |app| {
        app.set_tor_state(state);
        app.set_tor_text(text.into());
    });
}

/// The words a line is made of, in the window's language.
pub struct Words {
    pub starting: String,
    pub ready: String,
    pub ready_alone: String,
    pub failed: String,
}

fn words_of(app: &App) -> Words {
    Words {
        starting: settings::say(app, "tor.starting"),
        ready: settings::say(app, "tor.ready"),
        ready_alone: settings::say(app, "tor.readyAlone"),
        failed: settings::say(app, "tor.failed"),
    }
}

fn words(app: &Weak<App>) -> Words {
    app.upgrade().map_or_else(
        || Words { starting: String::new(), ready: String::new(), ready_alone: String::new(), failed: String::new() },
        |app| words_of(&app),
    )
}

/// One line for the foot of the sidebar: how far Tor has come, or the countries of the circuit to Proton.
pub fn line(status: &TorStatus, words: &Words) -> String {
    match status.state {
        TorState::Starting => words.starting.replace("{percent}", &status.percent.to_string()),
        TorState::Failed => words.failed.clone(),
        TorState::Ready if status.circuit.is_empty() => words.ready_alone.clone(),
        TorState::Ready => words.ready.replace("{path}", &status.circuit.join(" → ")),
    }
}

/// The warning, and Tor left if the person still wants to.
pub fn ask_to_leave(app: &App) {
    if actions::ask_to_leave_tor(app) {
        log::info!("Tor left before signing in");
        leave();
    }
}

/// Tor turned off, by the person's choice after a warning, and the app started again without it: no request of
/// this start goes out another way.
fn leave() {
    preferences::change(|preferences| {
        let route = preferences.tor.map_or_default(|choice| choice.route);
        preferences.tor = Some(preferences::TorChoice { on: false, route });
    });
    guard::relaunch();
}

/// A relay on the connection page: its country, and its address when the directory gave one.
pub fn hop_text(hop: &Hop) -> String {
    if hop.address.is_empty() { hop.country.clone() } else { format!("{} · {}", hop.country, hop.address) }
}

static RENEWING: AtomicBool = AtomicBool::new(false);

/// Whether new circuits are being built: until Proton has been reached over them, no others are asked for.
pub fn renewing() -> bool {
    RENEWING.load(Ordering::Relaxed)
}

/// New circuits for everything from now on, the open connections cut, and Proton reached over the new circuit at
/// once, so that the window shows it. Done when that request has come back, either way.
pub async fn new_circuits(service: Arc<Service>) -> pm_light_core::error::Result<()> {
    let Some(tor) = tor() else { return Ok(()) };
    if RENEWING.swap(true, Ordering::Relaxed) {
        return Ok(());
    }
    tor.new_circuits();
    let started = std::time::Instant::now();
    let reached = service.ping().await;
    RENEWING.store(false, Ordering::Relaxed);
    match &reached {
        Ok(()) => log::info!("Tor: Proton reached over the new circuit in {} ms", started.elapsed().as_millis()),
        Err(error) => log::warn!("Tor: Proton not reached over the new circuit: {}", error.kind()),
    }
    reached
}

#[cfg(test)]
mod tests;
