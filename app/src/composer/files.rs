//! The files of the letter being written: chosen, dropped, carried over from a forwarded mail, taken out again. One
//! that cannot be read is said so in the window: a letter must not leave without a file its writer believes is there.

use super::{DRAFT, FAILED_FILES, OPEN, touched};
use crate::{FileRow, view};
use pm_light_core::{
    compose::ComposeState,
    file_kind,
    model::{Message, OutgoingFile, SavedDraft},
    service::Service,
};
use slint::{ModelRc, VecModel};
use std::{path::PathBuf, rc::Rc, sync::Arc};

pub(super) fn show_files() {
    let row = |name: &str, mime: &str, size: u64| FileRow {
        name: name.into(),
        size: view::size_text(size).into(),
        kind: file_kind::by_name(name, mime).number(),
        ..FileRow::default()
    };
    let rows: Vec<FileRow> = DRAFT.lock().as_ref().map_or_else(Vec::new, |draft| {
        let existing = draft.state.existing.iter().map(|file| row(&file.name, &file.mime, file.size));
        let added = draft.state.files.iter().map(|file| row(&file.name, &file.mime, file.size));
        existing.chain(added).collect()
    });
    OPEN.with_borrow(|open| {
        if let Some(open) = open {
            open.window.set_files(ModelRc::from(Rc::new(VecModel::from(rows))));
        }
    });
}

/// Says in the window that a file is not in the letter.
pub(super) fn say_left_out() {
    OPEN.with_borrow(|open| {
        if let Some(open) = open {
            open.window.set_failed(FAILED_FILES);
        }
    });
}

pub(super) fn add_paths(service: &Arc<Service>, paths: Vec<PathBuf>) {
    let mut left_out = 0;
    for path in paths {
        let Ok(data) = std::fs::read(&path) else {
            left_out += 1;
            continue;
        };
        let data = service.prepared_file(data);
        let name = path.file_name().map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        let mime = mime_guess::from_path(&path).first_or_octet_stream().to_string();
        let size = data.len() as u64;
        let staged_id = service.stage_file(data);
        if let Some(draft) = DRAFT.lock().as_mut() {
            draft.state.files.push(OutgoingFile { name, mime, size, staged_id });
        }
    }
    show_files();
    touched();
    if left_out > 0 {
        log::warn!("{left_out} files could not be read and are not in the letter");
        say_left_out();
    }
}

/// The files of a mail being forwarded, and whether every one of them is here. Pictures inside its text are in the
/// text already.
pub(super) async fn carried_over(service: &Service, message: &Message) -> (Vec<OutgoingFile>, bool) {
    let (mut files, mut whole) = (Vec::new(), true);
    for file in message.attachments.iter().filter(|file| !file.inline) {
        match service.attachment(&message.meta.id, file, &message.address_id).await {
            Ok(data) => files.push(OutgoingFile {
                name: file.name.clone(),
                mime: file.mime.clone(),
                size: file.size,
                staged_id: service.stage_file(data),
            }),
            Err(error) => {
                log::warn!("a file of the forwarded mail is not in the letter: {}", error.kind());
                whole = false;
            }
        }
    }
    (files, whole)
}

pub(super) fn take_out(state: &mut ComposeState, index: usize) {
    let kept = state.existing.len();
    if index < kept {
        state.existing.remove(index);
    } else if index - kept < state.files.len() {
        state.files.remove(index - kept);
    }
}

/// What was saved is on the server now, and a later save must not upload it again. A file taken out while the save ran
/// stays out: the next save, seeing it in the draft and not in the letter, takes it off the server.
pub(super) fn settle_saved(state: &mut ComposeState, sent: &[OutgoingFile], saved: SavedDraft) {
    state.draft_id = Some(saved.id);
    for (file, attachment) in sent.iter().zip(saved.attachments) {
        if let Some(at) = state.files.iter().position(|one| one.staged_id == file.staged_id) {
            state.files.remove(at);
            state.existing.push(attachment);
        }
    }
}

#[cfg(test)]
mod tests;
