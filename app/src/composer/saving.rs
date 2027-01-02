//! The letter at Proton: saved as a draft, sent or thrown away, one at a time (`SAVING`).

use super::{
    DRAFT, Draft, FAILED_SEND, FAILED_WENT, OPEN, SAVING, STATUS_FAILED, STATUS_IDLE, STATUS_SAVED, STATUS_SAVING,
    files, leaving, set_status, show_files,
};
use pm_light_core::{
    Error, Result, Service,
    compose::{ComposeState, SendOptions},
};
use std::{sync::Arc, time::Instant};
use tokio::sync::MutexGuard;

/// Does `act` with the letter, unless there is none or it is over.
pub(super) fn writing<T>(act: impl FnOnce(&mut Draft) -> T) -> Option<T> {
    DRAFT.lock().as_mut().filter(|draft| !draft.over).map(act)
}

/// The letter is over. `None` when it was already, and then whoever ended it closes the window.
pub(super) fn end<T>(last_look: impl FnOnce(&ComposeState) -> T) -> Option<T> {
    writing(|draft| {
        draft.over = true;
        last_look(&draft.state)
    })
}

/// What the person typed since the last save goes to Proton as a draft.
pub(super) async fn save(service: Arc<Service>) {
    let _held = SAVING.lock().await;
    store(&service).await;
}

/// Saves until nothing written is left unsaved, and says whether that worked. The lock in hand says that no save is
/// under way, whose failure would come too late to be heard.
pub(super) async fn keep(service: &Arc<Service>, _held: &MutexGuard<'_, ()>) -> bool {
    while writing(|draft| draft.changed) == Some(true) {
        if !store(service).await {
            return false;
        }
    }
    true
}

async fn store(service: &Arc<Service>) -> bool {
    let taken = writing(|draft| {
        draft.changed = false;
        draft.state.clone()
    });
    let Some(mut snapshot) = taken else { return true };
    set_status(STATUS_SAVING);
    let mut result = service.save_draft(&mut snapshot).await;
    if matches!(result, Err(Error::AlreadySent)) {
        match went_before(service, None).await {
            Ok(over) => return over,
            Err(error) => result = Err(error),
        }
    }
    let status = writing(|draft| match result {
        Ok(saved) => {
            files::settle_saved(&mut draft.state, &snapshot.files, saved);
            if draft.changed { STATUS_IDLE } else { STATUS_SAVED }
        }
        Err(error) => {
            log::warn!("a draft was not saved: {}", error.kind());
            // It may have been made before the rest failed: the next try goes on with it.
            draft.state.draft_id = snapshot.draft_id;
            draft.changed = true;
            STATUS_FAILED
        }
    });
    let _ = slint::invoke_from_event_loop(show_files);
    status.into_iter().for_each(set_status);
    status != Some(STATUS_FAILED)
}

/// Proton says the letter went already: with a try whose answer never came, or from another device. Says whether it is
/// over. The very letter that was tried is. Anything else the window holds did not go, so it stays there as a new draft,
/// as Proton's web client does it, and the person is told.
async fn went_before(service: &Arc<Service>, chosen: Option<&SendOptions>) -> Result<bool> {
    let looked = writing(|draft| {
        let same = |(letter, options): &(ComposeState, SendOptions)| {
            *letter == draft.state && chosen.is_none_or(|chosen| chosen == options)
        };
        let scheduled = draft.tries.last().is_some_and(|(_, options)| options.deliver_at.is_some());
        let went = !draft.tries.is_empty() && draft.tries.iter().all(same);
        (draft.state.draft_id.clone(), went.then_some(scheduled), draft.state.existing.clone())
    });
    let Some((id, went, existing)) = looked else { return Ok(true) };
    if let Some(scheduled) = went {
        let _ = end(|_| ());
        leaving::for_good(service, id, if scheduled { crate::toasts::SCHEDULED } else { crate::toasts::SENT });
        return Ok(true);
    }
    // The files saved with the letter went with it, and the new draft needs its own.
    let files = match id {
        Some(id) if !existing.is_empty() => files::brought_back(service, &id, &existing).await?,
        _ => Vec::new(),
    };
    let _ = writing(|draft| {
        let still_in = files.into_iter().zip(&existing).filter(|(_, was)| draft.state.existing.contains(was));
        let files: Vec<_> = still_in.map(|(file, _)| file).collect();
        draft.state.files.splice(0..0, files);
        draft.state.existing.clear();
        draft.state.draft_id = None;
        draft.tries.clear();
        draft.changed = true;
    });
    let _ = slint::invoke_from_event_loop(|| {
        show_files();
        OPEN.with_borrow(|open| {
            if let Some(open) = open {
                open.window.set_sending(false);
                open.window.set_status(STATUS_IDLE);
                open.window.set_failed(FAILED_WENT);
                open.autosave.restart();
            }
        });
    });
    Ok(false)
}

/// Sends the letter as it stood when the person asked.
pub(super) async fn send(service: Arc<Service>, mut state: ComposeState, chosen: SendOptions) {
    // Waits for a running save: its draft and its files are the ones to send.
    let _held = SAVING.lock().await;
    let saved = writing(|draft| {
        state.draft_id.clone_from(&draft.state.draft_id);
        state.existing.clone_from(&draft.state.existing);
        state.files.clone_from(&draft.state.files);
    });
    if saved.is_none() {
        return;
    }
    let settings = service.mail_settings().await.ok();
    let delay = settings.as_ref().map_or(0, |settings| settings.delay_send_seconds);
    let scheduled = chosen.deliver_at.is_some();
    let (started, asked) = (Instant::now(), chosen.clone());
    let options = SendOptions {
        auto_save_contacts: settings.as_ref().map(|settings| settings.auto_save_contacts),
        delay_seconds: Some(delay),
        ..chosen
    };
    match service.send_composed(&mut state, options).await {
        Ok(id) => {
            let _ = end(|_| ());
            if delay > 0 && !scheduled {
                leaving::for_good(&service, Some(id.clone()), 0);
                crate::undo_send::offer(id, delay);
                return;
            }
            let what = if scheduled { "scheduled" } else { "sent" };
            log::info!("a message was {what} in {} ms", started.elapsed().as_millis());
            let notice = if scheduled { crate::toasts::SCHEDULED } else { crate::toasts::SENT };
            leaving::for_good(&service, Some(id), notice);
        }
        Err(Error::AlreadySent) => {
            if let Err(error) = went_before(&service, Some(&asked)).await {
                say_not_sent(&error);
            }
        }
        Err(error) => {
            // The next try sends this same draft: another would stay behind, and Proton refuses to send one twice, but
            // not two of the same words.
            let _ = writing(|draft| {
                draft.state.draft_id.clone_from(&state.draft_id);
                draft.tries.push((state, asked));
            });
            say_not_sent(&error);
        }
    }
}

fn say_not_sent(error: &Error) {
    log::warn!("a message was not sent: {}", error.kind());
    let _ = slint::invoke_from_event_loop(|| {
        OPEN.with_borrow(|open| {
            if let Some(open) = open {
                open.window.set_sending(false);
                open.window.set_failed(FAILED_SEND);
            }
        });
    });
}

/// Throws the letter away. A save under way is waited for: the draft it makes goes too.
pub(super) async fn discard(service: Arc<Service>) {
    let _held = SAVING.lock().await;
    let Some(id) = writing(|draft| draft.state.draft_id.clone()) else { return };
    let deleted = match &id {
        Some(id) => service.delete_permanently(std::slice::from_ref(id), "drafts").await.is_ok(),
        None => false,
    };
    let _ = end(|_| ());
    leaving::for_good(&service, id.filter(|_| deleted), 0);
}

#[cfg(test)]
mod tests;
