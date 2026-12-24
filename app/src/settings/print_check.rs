//! Checking a printed mail by its codes, or a file signed with a certificate. The page is drawn by `check.slint`;
//! this file opens the chooser, sorts what was chosen, and hands the answers to the page as cards.
//!
//! Neither check knows who a person is: a seal knows the key Proton lists for an address, and a certificate is
//! checked only against what comes in its file. The words on the page say so.

mod cards;

use super::{Ctx, rows};
use crate::{App, Check, CheckCard, CheckFact};
use cards::{Card, Chosen, Sorted};
use pm_light_core::{
    error::Error,
    proofs::{seal, signed},
    service::proofs::SheetReport,
};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::{path::Path, rc::Rc};

const SCAN_TYPES: [&str; 5] = ["png", "jpg", "jpeg", "webp", "pdf"];
const SIGNED_TYPES: [&str; 7] = ["p7s", "p7m", "p7c", "pem", "eml", "msg", "txt"];
const LARGEST_SCAN: u64 = 32 * 1024 * 1024;
/// At most this many files at once: a signature and its file, or the sheets of a printout.
const MOST_FILES: usize = 16;

pub fn page(ctx: &Ctx) {
    ctx.show(Vec::new());
    let Some(app) = ctx.app.upgrade() else { return };
    let check = app.global::<Check>();
    check.set_busy(false);
    check.set_chosen(SharedString::new());
    check.set_problem(SharedString::new());
    check.set_cards(ModelRc::default());
}

/// Wires the page's two actions, once, when the window is made.
/// `ctx` gives the account on screen at the moment it is asked.
pub fn connect(ctx: impl Fn() -> Ctx + Clone + 'static, app: &App) {
    let check = app.global::<Check>();
    let choosing = ctx.clone();
    check.on_choose(move || choose(&choosing()));
    check.on_check_codes(move || codes(&ctx()));
}

fn say(ctx: &Ctx) -> impl Fn(&str) -> String + '_ {
    |key| ctx.say(key)
}

fn begin(ctx: &Ctx, chosen: &str) {
    if let Some(app) = ctx.app.upgrade() {
        let check = app.global::<Check>();
        check.set_busy(true);
        check.set_chosen(chosen.into());
        check.set_problem(SharedString::new());
        check.set_cards(ModelRc::default());
    }
}

fn finish(ctx: &Ctx, cards: Vec<Card>) {
    let Some(app) = ctx.app.upgrade() else { return };
    let check = app.global::<Check>();
    check.set_busy(false);
    let drawn: Vec<CheckCard> = cards.into_iter().map(drawn).collect();
    check.set_cards(ModelRc::from(Rc::new(VecModel::from(drawn))));
}

fn problem(ctx: &Ctx, key: &str) {
    if let Some(app) = ctx.app.upgrade() {
        let check = app.global::<Check>();
        check.set_busy(false);
        check.set_cards(ModelRc::default());
        check.set_problem(ctx.say(key).into());
    }
}

fn drawn(card: Card) -> CheckCard {
    let facts: Vec<CheckFact> = card
        .facts
        .into_iter()
        .map(|(label, value, mono)| CheckFact { label: label.into(), value: value.into(), mono })
        .collect();
    let notes: Vec<SharedString> = card.notes.into_iter().map(SharedString::from).collect();
    CheckCard {
        tone: card.tone.into(),
        badge: card.badge.into(),
        headline: card.headline.into(),
        facts: ModelRc::from(Rc::new(VecModel::from(facts))),
        text: card.text.into(),
        notes: ModelRc::from(Rc::new(VecModel::from(notes))),
    }
}

/// The files chosen, read whole, or the key of the words that say why not.
fn pick(app: &App) -> Result<Option<Vec<Chosen>>, &'static str> {
    let Some(dialog) = crate::actions::file_dialog() else { return Ok(None) };
    let mut both: Vec<&str> = SCAN_TYPES.to_vec();
    both.extend(SIGNED_TYPES);
    let dialog = dialog
        .set_parent(&app.window().window_handle())
        .add_filter(app.global::<crate::Say>().invoke_text("check.choose".into()).as_str(), &both)
        .add_filter("*", &["*"]);
    let Some(picked) = dialog.pick_files() else { return Ok(None) };
    if picked.len() > MOST_FILES {
        return Err("check.unreadableFile");
    }
    let mut files = Vec::with_capacity(picked.len());
    for path in picked {
        let size = std::fs::metadata(&path).map_or(u64::MAX, |meta| meta.len());
        if size > u64::try_from(signed::LARGEST).unwrap_or(u64::MAX) {
            return Err("check.tooLarge");
        }
        let bytes = std::fs::read(&path).map_err(|_| "check.unreadableFile")?;
        files.push(Chosen { name: file_name(&path), bytes });
    }
    Ok(Some(files))
}

fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(String::new, |name| name.to_string_lossy().into_owned())
}

fn choose(ctx: &Ctx) {
    let Some(app) = ctx.app.upgrade() else { return };
    let files = match pick(&app) {
        Ok(Some(files)) if !files.is_empty() => files,
        Ok(_) => return,
        Err(key) => {
            log::info!("signature check: chosen files refused, {key}");
            problem(ctx, key);
            return;
        }
    };
    let names: Vec<String> = files.iter().map(|file| pm_light_core::safety::shown_line(&file.name, 80)).collect();
    log::info!("signature check: {} files chosen", files.len());
    match cards::sort(files) {
        Sorted::Scans(scans) => {
            if scans.iter().any(|scan| u64::try_from(scan.len()).unwrap_or(u64::MAX) > LARGEST_SCAN) {
                problem(ctx, "printCheck.unreadableScan");
                return;
            }
            begin(ctx, &names.join(" · "));
            let service = ctx.service.clone();
            // A failure is drawn on the page rather than said aloud, so that the page stops waiting.
            ctx.load(async move { Ok(service.check_scans(scans).await) }, sheets);
        }
        Sorted::Signed(jobs) => {
            begin(ctx, &names.join(" · "));
            let service = ctx.service.clone();
            let files: Vec<_> = jobs.iter().map(|job| (job.signature.clone(), job.content.clone())).collect();
            ctx.load(async move { Ok(service.check_signed(files).await) }, move |ctx, answers| match answers {
                Ok(answers) => {
                    let now = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map_or(0, |since| i64::try_from(since.as_secs()).unwrap_or(i64::MAX));
                    finish(ctx, cards::signed_cards(&say(ctx), &|at| rows::date_time(at), &jobs, &answers, now));
                }
                Err(error) => {
                    problem(ctx, "check.unreadableFile");
                    ctx.report(&error);
                }
            });
        }
    }
}

fn codes(ctx: &Ctx) {
    let Some(app) = ctx.app.upgrade() else { return };
    let codes = seal::pasted_codes(&app.global::<Check>().get_codes());
    begin(ctx, "");
    let service = ctx.service.clone();
    ctx.load(async move { Ok(service.check_sheets(codes, Vec::new()).await) }, sheets);
}

fn sheets(ctx: &Ctx, answer: Result<SheetReport, Error>) {
    match answer {
        Ok(report) => finish(ctx, cards::sheet_cards(&say(ctx), &|at| rows::moment(at), &report)),
        Err(Error::UnreadableScan) => problem(ctx, "printCheck.unreadableScan"),
        Err(error) => {
            problem(ctx, "check.unreadableFile");
            ctx.report(&error);
        }
    }
}
