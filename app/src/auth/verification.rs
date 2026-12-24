//! Proton's check that a person is signing in: its page over the window, the way back, and the browser instead of it.

use super::{LAID_OUT, STEP_CREDENTIALS, STEP_VERIFY, apply, show_error, show_step, who_was_silent};
use crate::{App, Auth, accounts, verify};
use pm_light_core::{Service, accounts::Accounts};
use slint::{ComponentHandle, Timer, Weak};
use std::sync::Arc;

pub(super) fn show(service: &Arc<Service>, app: &App, weak: &Weak<App>, address: &str) {
    show_step(app, STEP_VERIFY);
    let auth = app.global::<Auth>();
    auth.set_verify_address(address.into());
    auth.set_verify_in_browser(false);
    let language = sys_locale::get_locale().unwrap_or_default();
    let language = language.split(['-', '_']).next().unwrap_or("en").to_lowercase();
    let page = verify::page_url(address, &language, auth.get_dark());
    let (service, weak) = (service.clone(), weak.clone());
    // After a frame: the space for the page does not exist until the screen has been laid out, and a
    // webview opened into nothing stays invisible.
    Timer::single_shot(LAID_OUT, move || {
        let Some(app) = weak.upgrade() else { return };
        let reporting = weak.clone();
        let opened = page.is_some_and(|page| {
            verify::open(&app, &page, move |outcome| {
                let Some(app) = reporting.upgrade() else { return };
                match outcome {
                    verify::Outcome::Solved(solved) => ended(&service, &app, solved),
                    verify::Outcome::Closed => back_to_credentials(&service, &app),
                }
            })
        });
        app.global::<Auth>().set_verify_failed(!opened);
    });
}

fn ended(service: &Arc<Service>, app: &App, solved: Option<(String, String)>) {
    verify::close();
    let (service_too, weak) = (service.clone(), app.as_weak());
    app.global::<Auth>().set_busy(true);
    tokio::spawn(async move {
        let answer = service_too.continue_after_verification(solved).await;
        let silent = who_was_silent(&service_too, &answer).await;
        let (service, again) = (service_too.clone(), weak.clone());
        let _ = weak.upgrade_in_event_loop(move |app| match answer {
            _ if !accounts::on_screen(&service) => {}
            Ok(step) => apply(&service, &app, &again, step),
            // A wrong password cannot be fixed from the verification screen.
            Err(error) => {
                show_step(&app, STEP_CREDENTIALS);
                show_error(&app, &error, silent);
            }
        });
    });
}

fn back_to_credentials(service: &Arc<Service>, app: &App) {
    service.cancel_login();
    show_step(app, STEP_CREDENTIALS);
}

/// Proton's check of a person: back, in the browser, done, and the page kept over its place.
pub(super) fn connect(accounts: &'static Accounts, app: &App) {
    let auth = app.global::<Auth>();
    let weak = app.as_weak();
    auth.on_verify_back(move || {
        if let Some(app) = weak.upgrade() {
            back_to_credentials(&accounts.open(), &app);
        }
    });
    let weak = app.as_weak();
    auth.on_verify_in_browser_requested(move || {
        let Some(app) = weak.upgrade() else { return };
        let auth = app.global::<Auth>();
        auth.set_verify_in_browser(true);
        crate::outside::open_link(&auth.get_verify_address());
    });
    let weak = app.as_weak();
    auth.on_verify_done(move || {
        if let Some(app) = weak.upgrade() {
            ended(&accounts.open(), &app, None);
        }
    });
    let weak = app.as_weak();
    auth.on_verify_moved(move || {
        if let Some(app) = weak.upgrade() {
            verify::place(&app);
        }
    });
}
