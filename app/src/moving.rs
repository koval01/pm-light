//! What a version up to 0.5 kept lies under the name the app had before: its folders and its entries in the system's
//! secret store. The first start of a version with the present name takes all of it over, before anything reads it.
//!
//! The former folder of data is what says there is something to take over, so it goes last: a move that was cut short
//! begins again at the next start and finds what is left. Every secret is read before the first change, so a store that
//! refuses leaves everything as it was, and none is deleted before its copy was read back. What is already under the
//! present name is newer and stays. The journal and the caches are not moved: they go with the former folders.

use crate::{App, actions, guard, session, settings::say, single_instance};

mod folders;
mod secrets;
#[cfg(test)]
mod tests;

use folders::Folders;
use secrets::{Store, SystemStore};

const FORMER: &str = "org.koval-dev.proton-mail-light";

/// Why the move did not happen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stopped {
    /// The earlier version is open: it would write on under the former name.
    Running,
    /// The system did not give something out, or did not take it.
    Refused,
}

pub fn begin() -> Result<(), Stopped> {
    let Some(folders) = Folders::of_this_person().filter(Folders::are_left) else { return Ok(()) };
    if single_instance::runs(FORMER) {
        log::info!("the earlier version is open: nothing was taken over");
        return Err(Stopped::Running);
    }
    take_over(&folders, &SystemStore)?;
    #[cfg(windows)]
    forget_registration();
    Ok(())
}

/// The name `notifications` registered for the former identifier. One that stays does no harm.
#[cfg(windows)]
fn forget_registration() {
    let _ = windows_registry::CURRENT_USER.remove_tree(format!("Software\\Classes\\AppUserModelId\\{FORMER}"));
}

fn take_over(folders: &Folders, store: &impl Store) -> Result<(), Stopped> {
    let refused = |what: &'static str| {
        log::error!("what the earlier version kept was not taken over: {what}");
        Stopped::Refused
    };
    let kept = secrets::read(store).map_err(refused)?;
    folders.carry().map_err(|error| {
        log::error!("a folder stayed where it was: {}", error.kind());
        Stopped::Refused
    })?;
    secrets::write(store, &kept).map_err(refused)?;
    if secrets::delete(store, &kept) {
        folders.delete();
    }
    log::info!("{} secrets and the folders of the earlier version taken over", kept.len());
    Ok(())
}

/// The person's choice after a refusal: the app starts as if signed out.
fn start_anew(folders: &Folders, store: &impl Store) {
    secrets::forget(store);
    if let Err(error) = folders.carry() {
        log::warn!("a folder stayed where it was: {}", error.kind());
    }
    folders.delete();
}

/// Says why nothing was taken over, and starts the program again if the person wants to go on.
pub fn ask(app: &App, why: Stopped) {
    let (title, text, yes) = match why {
        Stopped::Running => ("moving.runningTitle", "moving.runningText", "moving.tryAgain"),
        Stopped::Refused => ("moving.refusedTitle", "moving.refusedText", "moving.anew"),
    };
    if !actions::confirmed(&say(app, title), &say(app, text), &say(app, yes), &say(app, "moving.quit")) {
        return;
    }
    if why == Stopped::Refused
        && let Some(folders) = Folders::of_this_person()
    {
        start_anew(&folders, &SystemStore);
    }
    guard::relaunch();
    guard::relaunch_if_asked();
}
