//! Leaving a letter: closing keeps it, and so does another account taking the window.

use super::{DRAFT, OPEN, SAVING, finish, finish_typing, save};
use crate::{actions, toasts};
use pm_light_core::Service;
use std::sync::Arc;

/// Keeps what was written: closing is not throwing away.
pub(super) fn close(service: &Arc<Service>) {
    OPEN.with_borrow(|open| {
        if let Some(open) = open {
            finish_typing(&open.window);
            open.autosave.stop();
        }
    });
    let service = service.clone();
    tokio::spawn(async move {
        let changed = DRAFT.lock().as_ref().is_some_and(|draft| draft.changed);
        if changed {
            save(service).await;
        }
        let saved = DRAFT.lock().as_ref().is_some_and(|draft| draft.state.draft_id.is_some());
        finish(if saved { crate::toasts::DRAFT } else { 0 });
    });
}

/// Before another account takes the window: the letter is kept as a draft of the account it was begun in. Runs `then` on the window's thread once nothing would be lost. A letter that could not be kept stays open, and
/// `then` never runs.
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
        drop(SAVING.lock().await);
        let changed = DRAFT.lock().as_ref().is_some_and(|draft| draft.changed);
        if changed {
            save(service).await;
            if DRAFT.lock().as_ref().is_some_and(|draft| draft.changed) {
                log::warn!("the letter was not kept, so the account stays");
                actions::toast(toasts::FAILED);
                return;
            }
            actions::toast(toasts::DRAFT);
        }
        let _ = slint::invoke_from_event_loop(then);
    });
}
