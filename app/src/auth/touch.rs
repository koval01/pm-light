//! Opening the app with Touch ID, and closing what an earlier version of it left open.

use super::{Auth, ERROR_TOUCH_ID, act};
use crate::{
    App,
    session::{self, Refusal},
};
use pm_light_core::{AuthStep, accounts::Accounts};
use slint::{ComponentHandle, SharedString};

pub(super) fn listen(accounts: &'static Accounts, app: &App) {
    let weak = app.as_weak();
    app.global::<Auth>().on_touch_unlock(move || {
        let Some(app) = weak.upgrade() else { return };
        let auth = app.global::<Auth>();
        auth.set_busy(true);
        auth.set_error(0);
        auth.set_error_text(SharedString::new());
        let reason = auth.get_touch_reason().to_string();
        let (service, weak) = (accounts.open(), weak.clone());
        tokio::spawn(async move {
            let asked = tokio::task::spawn_blocking(move || session::open_with_touch_id(&reason)).await;
            let answer = asked.unwrap_or(Err(Refusal::NotNow));
            let _ = weak.upgrade_in_event_loop(move |app| match answer {
                Ok(key) => {
                    let opened = service.clone();
                    act(&service, &app, async move { opened.unlock_with_key(key).await });
                }
                Err(refusal) => refused(&app, refusal),
            });
        });
    });
}

fn refused(app: &App, refusal: Refusal) {
    let auth = app.global::<Auth>();
    auth.set_busy(false);
    if refusal == Refusal::ForGood {
        auth.set_touch_id(false);
        auth.set_error(ERROR_TOUCH_ID);
    }
}

/// Up to 0.6.1 the key that opens the session lay beside it in the keychain. Whoever read both could open the session
/// without the password, and the mail on disk with it, so once the password opened the app all of these keys change.
/// Touch ID stays on, held by the chip from now on.
pub(super) async fn renew_what_lay_open(accounts: &'static Accounts, password: &str, step: &AuthStep) {
    if *step != AuthStep::Ready || !session::left_unlock_key() {
        return;
    }
    if let Err(error) = accounts.renew_keys(password).await {
        log::error!("the keys behind the app password stay as they were: {}", error.kind());
        return;
    }
    let Some(key) = accounts.open().lock_key() else { return };
    let sealed = tokio::task::spawn_blocking(move || session::seal_for_touch_id(&key)).await.unwrap_or(false);
    log::info!("new keys behind the app password, and Touch ID {}", if sealed { "stays on" } else { "is off" });
}
