//! Renews CI's own session of the test account, once at the start of a run, and writes the renewed one to the file
//! `RENEWED_SESSION` names, for `.github/workflows` to hand back to GitHub before anything else uses it. The session
//! comes from `LIVE_SESSION`. Never the app's session on the owner's Mac: a renewal rotates the tokens, and the copy
//! it came from would be signed out.
//!
//! Its output is public: it says only whether the renewal took, and errors by their kind.
//! Run it with `cargo run -p pm-light-core --example renew_session`.

use parking_lot::Mutex;
use pm_light_core::{AuthStep, PROTON_API, Service, SessionStore};
use std::{io::Write as _, process::ExitCode, sync::Arc};
use zeroize::Zeroizing;

/// A line of the report, to the terminal that runs this; a closed one is no reason to stop.
fn say(text: &str) {
    let _ = writeln!(std::io::stdout().lock(), "{text}");
}

/// Hands the service the session it was given, and keeps what the service saves in its place. Clearing it clears
/// nothing outside: the secret stays as it was, for its owner to replace.
struct Kept {
    given: Zeroizing<String>,
    saved: Mutex<Option<Zeroizing<String>>>,
}

impl SessionStore for Kept {
    fn load(&self) -> Option<String> {
        Some(self.given.to_string())
    }
    fn save(&self, value: &str) {
        *self.saved.lock() = Some(Zeroizing::new(value.to_string()));
    }
    fn clear(&self) {
        *self.saved.lock() = None;
    }
}

/// Written only by this account, and only if no file is there yet: nothing else may read it or be overwritten.
fn write_private(path: &str, text: &str) -> std::io::Result<()> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)?.write_all(text.as_bytes())
}

async fn renewed(given: Zeroizing<String>) -> Result<Zeroizing<String>, String> {
    let store = Arc::new(Kept { given: given.clone(), saved: Mutex::new(None) });
    let service = Service::new(PROTON_API, store.clone(), Box::new(|_| {})).map_err(|e| e.kind().to_string())?;
    let step = service.restore().await.map_err(|e| e.kind().to_string())?;
    if step != AuthStep::Ready {
        return Err(format!("the session did not open: {step:?}"));
    }
    service.renew_session().await.map_err(|e| e.kind().to_string())?;
    let saved = store.saved.lock().take().ok_or("nothing was saved")?;
    if *saved == *given {
        return Err("the session came back unchanged".to_string());
    }
    Ok(saved)
}

fn main() -> ExitCode {
    let given = std::env::var("LIVE_SESSION").ok().filter(|value| !value.trim().is_empty()).map(Zeroizing::new);
    let (Some(given), Some(path)) = (given, std::env::var("RENEWED_SESSION").ok()) else {
        say("LIVE_SESSION and RENEWED_SESSION are both needed");
        return ExitCode::FAILURE;
    };
    let runtime = match tokio::runtime::Builder::new_multi_thread().enable_all().build() {
        Ok(runtime) => runtime,
        Err(error) => {
            say(&format!("no runtime: {:?}", error.kind()));
            return ExitCode::FAILURE;
        }
    };
    match runtime.block_on(renewed(given)) {
        Ok(session) => match write_private(&path, &session) {
            Ok(()) => {
                say(&format!("the session was renewed ({} bytes)", session.len()));
                ExitCode::SUCCESS
            }
            Err(error) => {
                say(&format!("the renewed session could not be written: {:?}", error.kind()));
                ExitCode::FAILURE
            }
        },
        Err(why) => {
            say(&format!("the session was not renewed: {why}"));
            ExitCode::FAILURE
        }
    }
}
