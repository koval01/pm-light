//! Starting with the system from inside Flatpak's sandbox. What the app writes there never reaches the desktop's own
//! folder of programs to start, so the desktop is asked through its portal, and may ask the person. The portal does not
//! tell later what it agreed to, so the preferences keep its answer.

use crate::preferences;
use ashpd::desktop::background::Background;
use pm_light_core::Error;
use std::time::Duration;

/// The program as the sandbox knows it.
const PROGRAM: &str = "pm-light";
/// Long enough for a person to answer, and not forever when nothing does.
const WAIT: Duration = Duration::from_mins(2);

pub fn enabled() -> bool {
    preferences::get().starts_with_system
}

/// Asks, and keeps what was agreed. An error when the desktop refused or cannot do it.
pub async fn set(on: bool, reason: String) -> Result<(), Error> {
    let agreed = match tokio::time::timeout(WAIT, ask(on, &reason)).await {
        Ok(Ok(agreed)) => agreed,
        Ok(Err(_)) => {
            log::warn!("the desktop's portal did not answer about starting with the system");
            return Err(Error::other("no portal for starting with the system"));
        }
        Err(_) => {
            log::warn!("nobody answered about starting with the system");
            return Err(Error::other("no answer about starting with the system"));
        }
    };
    preferences::change(|preferences| preferences.starts_with_system = agreed);
    if agreed == on { Ok(()) } else { Err(Error::other("the desktop refused to change what starts with it")) }
}

async fn ask(on: bool, reason: &str) -> Result<bool, ashpd::Error> {
    let request =
        Background::request().reason(reason).auto_start(on).command([PROGRAM, super::HIDDEN]).dbus_activatable(false);
    Ok(request.send().await?.response()?.auto_start())
}
