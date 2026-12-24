//! The long run: after the account check drew its mail, the window is driven at random for as long as it was told,
//! `--soak-minutes=<n>`, through what a person does with it. Mail is opened, stepped through and scrolled; folders,
//! search, settings, letters, previews, the palette and contacts are opened and left; the look, the zoom and the
//! window's size change; the list is reloaded; the window is minimised, put away, brought back and put over the whole
//! screen; switches are turned, the other engine draws a mail, the interface changes its language, and the search
//! builder and the print dialog open. Some of it comes at a person's pace, some faster than anyone clicks, in rushes of
//! forty through the mail and the folders, and now and then nothing comes for a while. A seed, `--soak-seed=<n>` or the clock's, makes a run repeatable.
//!
//! Beside it, `watch.rs` measures how long the window keeps a person waiting, the peaks of memory between the minutes
//! and the processor's time. Once the run is over, the app is left alone for a minute with its window in sight and for
//! one with it minimised: what the processor does then, it does for no one.
//!
//! Every minute the memory the app takes is written down, and at the end `<file>.soak` holds the minutes, the actions
//! taken, the memory of each minute, and every request to Proton summed up by `pm_light_core::request_log`: numbers and
//! paths without ids only. CI judges them (`scripts/soak-report.sh`). Nothing of the account changes: a check refuses
//! every request but a read (`checks`). `--soak-tor` takes the way through Tor, for CI to see that nothing passes it.
//!
//! `--soak-pressure`: once the run is over, CI puts the system under memory pressure and says so with
//! `<file>.pressed`; the memory is then measured again and added to `<file>.soak`. What WebKit and the heaps give back
//! then was a cache that the system takes back when it needs to; what stays is held.

mod actions;
mod watch;

use crate::{App, memory};
use actions::{Action, RUSHED, WEIGHTS, perform, put_away};
use pm_light_core::{Service, model::MessageMeta, request_log::RequestLog};
use rand::{RngExt, SeedableRng, rngs::StdRng, seq::IndexedRandom};
use slint::{ComponentHandle, Timer, TimerMode, Weak};
use std::{
    cell::RefCell,
    collections::BTreeMap,
    fmt::Write as _,
    ops::RangeInclusive,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};
use watch::Watch;

const MINUTES: &str = "--soak-minutes=";
const SEED: &str = "--soak-seed=";
const THROUGH_TOR: &str = "--soak-tor";
const PRESSURE: &str = "--soak-pressure";
/// How long the end of a run waits for the system's memory pressure, and then for what is given back.
const PRESSURE_PATIENCE: Duration = Duration::from_secs(180);
const AFTER_PRESSURE: Duration = Duration::from_secs(10);
/// Between two actions, in milliseconds: mostly a person's pace, from quick to unhurried; a restless hand, one in four,
/// which starts the next thing before the last has ended; and one in thirty a rest, in which the app lets go of what it
/// keeps ready.
const PACE: RangeInclusive<u64> = 500..=2500;
const RESTLESS: RangeInclusive<u64> = 20..=200;
const REST: RangeInclusive<u64> = 8_000..=15_000;
/// How many actions a rush takes, each after a restless pause.
const RUSH: u32 = 40;
const MINUTE: Duration = Duration::from_secs(60);
/// After the last action, before the app is measured alone: what it asked for arrives and is drawn.
const SETTLING: Duration = Duration::from_secs(15);
fn argument(prefix: &str) -> Option<String> {
    crate::program::arguments().find_map(|argument| argument.strip_prefix(prefix).map(str::to_string))
}

/// The minutes asked for, when this start is a long run.
pub fn minutes() -> Option<u64> {
    argument(MINUTES).and_then(|text| text.parse().ok()).filter(|minutes| *minutes > 0)
}

/// Whether the long run goes through Tor.
pub fn through_tor() -> bool {
    crate::program::arguments().any(|argument| argument == THROUGH_TOR)
}

struct Soak {
    service: Arc<Service>,
    app: Weak<App>,
    rows: Vec<MessageMeta>,
    random: StdRng,
    seed: u64,
    until: Instant,
    started: Instant,
    taken: BTreeMap<Action, u64>,
    memory: Vec<memory::Parts>,
    watch: Watch,
    /// How often the window was found minimised though it had been brought back: the run then drives nothing.
    not_back: u64,
    /// The last actions taken, the latest first: the journal names them when the window is found minimised.
    last: [Option<Action>; 3],
    requests: Arc<RequestLog>,
    note: PathBuf,
    /// Something open that the next action puts away first: a letter, settings, a preview, the palette, contacts.
    open: Option<Action>,
    /// Actions left of a rush.
    rush: u32,
    timer: Timer,
    clock: Timer,
}

thread_local! {
    static SOAK: RefCell<Option<Soak>> = const { RefCell::new(None) };
}

fn beside(note: &Path, ending: &str) -> PathBuf {
    let mut name = note.as_os_str().to_os_string();
    name.push(ending);
    PathBuf::from(name)
}

/// From the account check, once its note is written.
pub fn start(app: &App, note: PathBuf, minutes: u64) {
    let Some((service, rows)) = crate::screen_tour::take_seen() else { return };
    let seed = argument(SEED).and_then(|text| text.parse().ok()).unwrap_or_else(|| {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs())
    });
    log::info!("the long run: {minutes} minutes, seed {seed}, {} mails", rows.len());
    let requests = service.record_requests();
    let soak = Soak {
        service,
        app: app.as_weak(),
        rows,
        random: StdRng::seed_from_u64(seed),
        seed,
        until: Instant::now() + MINUTE * u32::try_from(minutes).unwrap_or(u32::MAX),
        started: Instant::now(),
        taken: BTreeMap::new(),
        memory: Vec::new(),
        watch: Watch::start(),
        not_back: 0,
        last: [None; 3],
        requests,
        note,
        open: None,
        rush: 0,
        timer: Timer::default(),
        clock: Timer::default(),
    };
    soak.clock.start(TimerMode::Repeated, MINUTE, measure);
    SOAK.set(Some(soak));
    next_after_a_while();
}

fn next_after_a_while() {
    SOAK.with_borrow_mut(|soak| {
        if let Some(soak) = soak {
            let pause = if soak.rush > 0 {
                Duration::from_millis(soak.random.random_range(RESTLESS))
            } else {
                pause(&mut soak.random)
            };
            soak.timer.start(TimerMode::SingleShot, pause, act);
        }
    });
}

fn pause(random: &mut StdRng) -> Duration {
    let range = match random.random_range(0..60) {
        0..2 => REST,
        2..17 => RESTLESS,
        _ => PACE,
    };
    Duration::from_millis(random.random_range(range))
}

fn measure() {
    SOAK.with_borrow_mut(|soak| {
        if let Some(soak) = soak {
            let parts = memory::settled_parts().unwrap_or(memory::Parts { megabytes: 0, own_megabytes: 0, processes: 0 });
            soak.memory.push(parts);
            soak.watch.minute();
            let asked = soak.requests.summary().total;
            log::info!(
                "the long run: minute {}, {} MB, {} MB of it the program's own, in {} processes, {asked} requests so far",
                soak.memory.len(),
                parts.megabytes,
                parts.own_megabytes,
                parts.processes
            );
        }
    });
}

/// One action, chosen at random by weight, after whatever was left open is put away.
fn act() {
    let chosen = SOAK.with_borrow_mut(|soak| {
        let soak = soak.as_mut()?;
        if Instant::now() >= soak.until {
            return None;
        }
        let action = if soak.rush > 0 {
            soak.rush -= 1;
            *RUSHED.choose(&mut soak.random)?
        } else {
            WEIGHTS.choose_weighted(&mut soak.random, |(_, weight)| *weight).ok()?.0
        };
        if action == Action::Rush {
            soak.rush = RUSH;
        }
        *soak.taken.entry(action).or_default() += 1;
        soak.watch.doing(action.name());
        let pick = soak.random.random::<u64>();
        let app = soak.app.upgrade()?;
        // The system is asked as well: the toolkit's copy may say the window is back when it is not.
        let minimised = app.window().is_minimized() || crate::bring_back::minimised_on_screen(&app) == Some(true);
        if soak.open != Some(Action::Minimise) && minimised {
            soak.not_back += 1;
            log::warn!(
                "the long run found the window minimised after it was brought back: the system says {}, after {}",
                actions::minimised_on_screen(&app),
                last_names(&soak.last)
            );
        }
        soak.last = [Some(action), soak.last[0], soak.last[1]];
        Some((soak.service.clone(), app, soak.rows.clone(), soak.open.take(), action, pick))
    });
    let Some((service, app, rows, open, action, pick)) = chosen else {
        finish();
        return;
    };
    if let Some(open) = open {
        put_away(&app, open);
    }
    // What was done last is what the journal shows before a crash that the app could not record.
    log::debug!("the long run: {action:?}");
    let left_open = perform(&service, &app, &rows, action, pick);
    SOAK.with_borrow_mut(|soak| {
        if let Some(soak) = soak {
            soak.open = left_open.then_some(action);
        }
    });
    next_after_a_while();
}

/// The actions taken last, the latest first, by their fixed names.
fn last_names(last: &[Option<Action>]) -> String {
    let names: Vec<&str> = last.iter().flatten().map(|action| action.name()).collect();
    if names.is_empty() { "nothing".to_owned() } else { names.join(", ") }
}

/// What `<file>.soak` holds: numbers, and paths without ids.
fn report(soak: &Soak) -> String {
    let mut text = String::new();
    let minutes = soak.started.elapsed().as_secs() / 60;
    let _ = writeln!(text, "minutes={minutes}\nseed={}", soak.seed);
    for (action, count) in &soak.taken {
        let _ = writeln!(text, "action {}={count}", action.name());
    }
    let _ = writeln!(text, "found minimised={}", soak.not_back);
    let _ = writeln!(text, "memory MB={}", joined(&soak.memory, |parts| parts.megabytes.to_string()));
    // The program's own part, and how many processes the figure adds up: a leak in the program grows the first, a
    // webview that is never let go the second.
    let _ = writeln!(text, "own memory MB={}", joined(&soak.memory, |parts| parts.own_megabytes.to_string()));
    let _ = writeln!(text, "processes={}", joined(&soak.memory, |parts| parts.processes.to_string()));
    let summary = soak.requests.summary();
    let _ = writeln!(
        text,
        "requests={}\nrefused={}\nmost in a minute={}\nmost pictures in a minute={}\nturned away at the door to nowhere={}",
        summary.total,
        summary.refused,
        summary.most_in_a_minute,
        summary.most_pictures_in_a_minute,
        crate::nowhere::turned_away()
    );
    for (kind, count) in &summary.by_kind {
        let _ = writeln!(text, "asked {kind}={count}");
    }
    for (kind, count) in &summary.repeats {
        let _ = writeln!(text, "repeated {kind}={count}");
    }
    for (kind, count) in &summary.turned_down {
        let _ = writeln!(text, "answered {kind}={count}");
    }
    text
}

fn joined(memory: &[memory::Parts], figure: impl Fn(&memory::Parts) -> String) -> String {
    memory.iter().map(figure).collect::<Vec<_>>().join(",")
}

fn finish() {
    let Some(soak) = SOAK.take() else { return };
    soak.clock.stop();
    let text = report(&soak) + &soak.watch.end();
    log::info!("the long run ended after {} actions", soak.taken.values().sum::<u64>());
    if let (Some(app), Some(open)) = (soak.app.upgrade(), soak.open) {
        put_away(&app, open);
    }
    // Whoever clicks beside the app stops here: from now on it is left alone.
    let _ = std::fs::write(beside(&soak.note, ".quiet"), "quiet\n");
    let (app, note) = (soak.app, soak.note);
    Timer::single_shot(SETTLING, move || {
        left_alone("quiet", text, move |text| {
            if let Some(app) = app.upgrade() {
                app.window().set_minimized(true);
            }
            left_alone("minimised", text, move |text| {
                if let Some(app) = app.upgrade() {
                    crate::bring_back::bring_back(&app);
                }
                written(note, &text);
            });
        });
    });
}

/// Measures what the processor does in a minute in which no one asks anything of the app.
fn left_alone(how: &'static str, mut text: String, then: impl FnOnce(String) + 'static) {
    let mut clock = watch::Clock::default();
    let (before, since) = (clock.read(), Instant::now());
    Timer::single_shot(MINUTE, move || {
        let spent = watch::spent_between(&before, &clock.read());
        // A minimised window's timers may run late: the figure is for a minute whatever it took.
        let minute = u128::from(spent) * MINUTE.as_millis() / since.elapsed().as_millis().max(1);
        log::info!("the long run: {minute} ms of the processor in a minute left alone, {how}");
        let _ = writeln!(text, "{how} processor ms={minute}");
        then(text);
    });
}

fn written(note: PathBuf, text: &str) {
    let _ = std::fs::write(beside(&note, ".soak"), text);
    let _ = std::fs::write(beside(&note, ".done"), "done\n");
    if crate::program::arguments().any(|argument| argument == PRESSURE) {
        look_for_pressure(note, Instant::now() + PRESSURE_PATIENCE);
    }
}

fn look_for_pressure(note: PathBuf, deadline: Instant) {
    Timer::single_shot(Duration::from_secs(1), move || {
        if beside(&note, ".pressed").exists() {
            Timer::single_shot(AFTER_PRESSURE, move || measure_after_pressure(&note));
        } else if Instant::now() < deadline {
            look_for_pressure(note, deadline);
        } else {
            log::warn!("the long run: no memory pressure came");
        }
    });
}

fn measure_after_pressure(note: &Path) {
    let Some(parts) = memory::settled_parts() else { return };
    log::info!(
        "the long run: after the system's memory pressure, {} MB, {} MB of it the program's own, in {} processes",
        parts.megabytes,
        parts.own_megabytes,
        parts.processes
    );
    let mut text = std::fs::read_to_string(beside(note, ".soak")).unwrap_or_default();
    let _ = writeln!(
        text,
        "memory after pressure MB={}\nown memory after pressure MB={}\nprocesses after pressure={}",
        parts.megabytes, parts.own_megabytes, parts.processes
    );
    let _ = std::fs::write(beside(note, ".soak"), text);
    let _ = std::fs::write(beside(note, ".measured"), "measured\n");
}

#[cfg(test)]
mod tests;
