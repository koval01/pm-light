//! The pictures a mail asks for from elsewhere. A mail that gets them by itself waits a moment for them, so that it is
//! not seen once without and once with them.

use super::OPEN;
use crate::{App, mail_view};
use pm_light_core::service::Service;
use slint::{ComponentHandle as _, Timer, TimerMode, Weak};
use std::{cell::RefCell, sync::Arc, time::Duration};
use tokio::task::AbortHandle;

/// How long a mail stays behind its placeholders for its pictures. One that waits longer is read without them.
const WAIT: Duration = Duration::from_millis(600);

thread_local! {
    /// The mail that waits, as it is without its pictures.
    static WAITING: RefCell<Option<String>> = const { RefCell::new(None) };
    static PATIENCE: Timer = Timer::default();
    /// The task that brings the pictures of the mail on screen.
    static COMING: RefCell<Option<AbortHandle>> = const { RefCell::new(None) };
}

/// Draws a mail just opened, at once or, with its pictures on their way, once they come.
pub fn open(app: &App, html: &str, coming: bool) {
    mail_view::settle(app, html);
    if coming { wait(app, html) } else { mail_view::show_finished(app, html) }
}

/// Draws the mail on screen as its sender made it, with the pictures it was shown with.
pub fn show_original(service: &Arc<Service>, app: &App) {
    let Some(message) = OPEN.lock().clone() else { return };
    app.set_page_dark(false);
    if app.get_images_held() {
        let held_back = service.with_embedded_held_back(&message);
        mail_view::show(app, held_back.as_deref().unwrap_or(&message.safe_body));
    } else {
        show_images(service, &app.as_weak());
    }
}

/// Holds `html` back until its pictures come or the wait is over.
fn wait(app: &App, html: &str) {
    WAITING.set(Some(html.to_string()));
    app.set_page_coming(true);
    PATIENCE.with(|timer| {
        timer.start(TimerMode::SingleShot, WAIT, || {
            if let (Some(html), Some(app)) = (WAITING.take(), crate::actions::main_window()) {
                app.set_page_coming(false);
                mail_view::show_finished(&app, &html);
            }
        });
    });
}

/// Takes the place of the task before, which ends: stepping through the list started one for every mail passed, and each
/// went on to put megabytes of pictures together for a page nobody would see.
fn only(task: Option<AbortHandle>) {
    if let Some(before) = COMING.replace(task) {
        before.abort();
    }
}

/// The mail is left before its pictures came, and they are no longer fetched.
pub fn forget() {
    only(None);
    PATIENCE.with(Timer::stop);
    if WAITING.take().is_some()
        && let Some(app) = crate::actions::main_window()
    {
        app.set_page_coming(false);
    }
}

/// Whether the mail had not been shown yet.
fn still_waiting() -> bool {
    PATIENCE.with(Timer::stop);
    WAITING.take().is_some()
}

/// Whether the mail whose pictures came is the one on screen: another opened in the meantime keeps its own page. With
/// another row chosen, the mail still held is already on its way out.
fn on_screen(open: Option<&str>, opening: bool, id: &str) -> bool {
    open == Some(id) && !opening
}

/// Images come through Proton's proxy and arrive as part of the page, so the webview stays
/// unable to fetch anything itself, and a sender never sees this computer's address.
pub fn show_images(service: &Arc<Service>, app: &Weak<App>) {
    let Some(message) = OPEN.lock().clone() else { return };
    if let Some(window) = app.upgrade() {
        window.set_images_loading(true);
    }
    let (service, app) = (service.clone(), app.clone());
    let task = tokio::spawn(async move {
        let urls = message.protection.images.iter().map(|image| image.url.clone()).collect();
        let html = service.with_remote_images(&message.safe_body, urls).await;
        let _ = app.upgrade_in_event_loop(move |app| {
            let open = OPEN.lock().as_ref().map(|open| open.meta.id.clone());
            if !on_screen(open.as_deref(), app.get_opening(), &message.meta.id) {
                return;
            }
            app.set_images_held(false);
            app.set_images_loading(false);
            if still_waiting() {
                app.set_page_coming(false);
                mail_view::show_finished(&app, &html);
            } else {
                mail_view::show(&app, &html);
            }
        });
    });
    only(Some(task.abort_handle()));
}

#[cfg(test)]
mod tests;
