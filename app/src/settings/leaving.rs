//! Leaving the settings: back to the mail, or with the account they were about.

use super::{Ctx, GENERATION, guarded_pages, mail_pages, program_pages};
use crate::{App, Settings, view};
use pm_light_core::Service;
use slint::{ComponentHandle, ModelRc};
use std::sync::Arc;

/// The session is gone or another account takes its place, and what these pages showed goes with it.
pub fn abandon(app: &App) {
    GENERATION.set(GENERATION.get() + 1);
    program_pages::forget();
    guarded_pages::forget();
    mail_pages::EDITING.lock().take();
    mail_pages::REPLY.lock().take();
    let settings = app.global::<Settings>();
    settings.set_open(false);
    settings.set_sections(ModelRc::default());
}

/// Settings closed from one of its pages, for something that happens in the window behind it.
pub fn close_for(ctx: &Ctx) {
    if let Some(app) = ctx.app.upgrade() {
        close(&ctx.service, &app);
    }
}

pub(super) fn close(service: &Arc<Service>, app: &App) {
    GENERATION.set(GENERATION.get() + 1);
    program_pages::forget();
    guarded_pages::forget();
    let settings = app.global::<Settings>();
    settings.set_open(false);
    settings.set_sections(ModelRc::default());
    settings.set_tabs(ModelRc::default());
    // The message being read comes back, not its row: the row may have left the list meanwhile, and a conversation's
    // id is no message's.
    if let Some(id) = view::open_message_id() {
        view::open_mail(service, &app.as_weak(), &id);
    }
}
