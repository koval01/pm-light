//! Puts the session in `LIVE_SESSION` where the app keeps one, in the system's own store: the keychain, Windows'
//! credentials or the Secret Service. For CI's account check, on a machine that is thrown away after the run.
//! `LIVE_SESSION_SECOND`, when it is set, is a second account's, which starts at rest beside the first.
//! Prints nothing of the session. Run it with `cargo run -p pm-light --example seed_session`.

use keyring::Entry;
use pm_light_core::accounts::{FIRST, Known, name_for};
use std::io::Write as _;
use std::process::ExitCode;

const SESSION: &str = "session";
/// The slot of the second account, any the app could have made.
const SECOND: &str = "0123456789abcdef";

/// A line of the report, to the terminal that runs this; a closed one is no reason to stop.
fn say(text: &str) {
    let _ = writeln!(std::io::stdout().lock(), "{text}");
}

fn given(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|value| !value.trim().is_empty())
}

fn keep(entry: &str, value: &str) -> keyring::Result<()> {
    Entry::new("org.koval-dev.pm-light", entry)?.set_password(value)?;
    say(&format!("{} bytes are in the system's store", value.len()));
    Ok(())
}

/// As the app keeps two accounts: each session by its slot, and the list of them (`session.rs`).
fn seed(first: &str, second: Option<&str>) -> keyring::Result<()> {
    keep(&name_for(FIRST, SESSION), first)?;
    let Some(second) = second else { return Ok(()) };
    keep(&name_for(SECOND, SESSION), second)?;
    let known = Known { beside: vec![SECOND.to_string()], ..Known::default() };
    let list = serde_json::to_string(&known).map_err(|_| keyring::Error::NoEntry)?;
    keep("accounts", &list)
}

fn main() -> ExitCode {
    let Some(session) = given("LIVE_SESSION") else {
        say("no session in LIVE_SESSION");
        return ExitCode::FAILURE;
    };
    match seed(&session, given("LIVE_SESSION_SECOND").as_deref()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            say(&format!("the session could not be stored: {}", kind(&error)));
            ExitCode::FAILURE
        }
    }
}

const fn kind(error: &keyring::Error) -> &'static str {
    match error {
        keyring::Error::PlatformFailure(_) => "the platform failed",
        keyring::Error::NoStorageAccess(_) => "no access to the store",
        keyring::Error::NoEntry => "no entry",
        keyring::Error::BadEncoding(_) => "bad encoding",
        keyring::Error::TooLong(..) => "too long",
        keyring::Error::Invalid(..) => "invalid",
        keyring::Error::Ambiguous(_) => "ambiguous",
        _ => "other",
    }
}
