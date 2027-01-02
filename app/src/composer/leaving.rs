//! Leaving a letter: closing keeps it, and so does another account taking the window.

use super::{OPEN, SAVING, finish, finish_typing, saving};
use crate::{App, actions, toasts, view};
use pm_light_core::Service;
use slint::ComponentHandle as _;
use std::sync::Arc;

/// Keeps what was written: closing is not throwing away. A letter that could not be kept stays open and says so, and one
/// being sent stays until that is over.
pub(super) fn close(service: &Arc<Service>) {
    let sending = OPEN.with_borrow(|open| {
        open.as_ref().is_some_and(|open| {
            finish_typing(&open.window);
            open.autosave.stop();
            open.window.get_sending()
        })
    });
    if !sending {
        drop(tokio::spawn(close_once_kept(service.clone())));
    }
}

pub(super) async fn close_once_kept(service: Arc<Service>) {
    let held = SAVING.lock().await;
    if !saving::keep(&service, &held).await {
        log::warn!("the letter was not kept, so it stays open");
        return;
    }
    if let Some(saved) = saving::end(|state| state.draft_id.is_some()) {
        finish(if saved { toasts::DRAFT } else { 0 });
    }
}

/// Before another account takes the window: the letter is kept as a draft of the account it was begun in. Runs `then` on
/// the window's thread once nothing would be lost. A letter that could not be kept stays open, and `then` never runs.
pub fn put_away(service: &Arc<Service>, then: impl FnOnce() + Send + 'static) {
    OPEN.with_borrow(|open| {
        if let Some(open) = open {
            finish_typing(&open.window);
            open.autosave.stop();
        }
    });
    let service = service.clone();
    tokio::spawn(async move {
        // One on its way out is waited for.
        let held = SAVING.lock().await;
        let changed = saving::writing(|draft| draft.changed) == Some(true);
        if !saving::keep(&service, &held).await {
            log::warn!("the letter was not kept, so the account stays");
            actions::toast(toasts::FAILED);
            return;
        }
        if changed && saving::writing(|_| ()).is_some() {
            actions::toast(toasts::DRAFT);
        }
        let _ = slint::invoke_from_event_loop(then);
    });
}

/// The letter `id` went out or was thrown away.
pub(super) fn for_good(service: &Arc<Service>, id: Option<String>, notice: i32) {
    let service = service.clone();
    let _ = slint::invoke_from_event_loop(move || {
        if let Some((app, id)) = actions::main_window().zip(id) {
            stop_reading(&service, &app, &id);
        }
    });
    finish(notice);
}

/// A draft that is no more leaves the pane beside the list too, where it would still offer to be edited.
pub fn stop_reading(service: &Arc<Service>, app: &App, id: &str) {
    if view::current_id().as_deref() == Some(id) {
        view::close_mail(service, &app.as_weak());
    }
}
