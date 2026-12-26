//! What is done with what was chosen in a menu: the bar's, the tray's, and those in the window.

use super::{
    BLOCK, CHOICE, CHOOSING, COPY_PICTURE, DETAILS, FROM, HEADERS, LABEL, LATER, MOVE, NEXT_WEEK, OPEN, PRINT,
    PROTECTION, QUIT, SAVE_EML, SHARE, SOURCE, TOMORROW,
};
use crate::{App, actions, mail_picture, menu, palette, print_dialog, view};
use pm_light_core::timing::SnoozeChoice;

/// What a menu does with the app locked too: the window, the end of it, and editing in the password's field.
fn works_locked(id: &str) -> bool {
    matches!(id, OPEN | QUIT) || id.starts_with(menu::EDIT)
}

pub fn handle(app: &App, id: &str) {
    if !works_locked(id) && crate::auth::refuses(app, "a menu") {
        return;
    }
    match id {
        OPEN => crate::bring_back::bring_back(app),
        menu::COMPOSE => app.invoke_compose("new".into()),
        menu::SYNC => app.invoke_reload(),
        menu::PALETTE => {
            if let Some(service) = actions::service() {
                palette::open(&service, app);
            }
        }
        QUIT => {
            if !crate::checks::refuses("quitting") {
                drop(slint::quit_event_loop());
            }
        }
        DETAILS => view::open_info(1),
        PROTECTION => view::open_info(2),
        HEADERS => view::open_info(3),
        SOURCE => view::open_info(4),
        SAVE_EML => actions::save_eml(),
        PRINT => {
            if let Some(service) = actions::service() {
                print_dialog::open(&service, app);
            }
        }
        BLOCK => actions::block_sender(),
        COPY_PICTURE | SHARE => {
            if let Some(service) = actions::service() {
                let purpose = if id == SHARE { mail_picture::Purpose::Share } else { mail_picture::Purpose::Copy };
                mail_picture::take(&service, app, purpose);
            }
        }
        LATER => actions::snooze(SnoozeChoice::Later),
        TOMORROW => actions::snooze(SnoozeChoice::Tomorrow),
        NEXT_WEEK => actions::snooze(SnoozeChoice::NextWeek),
        _ => {
            #[cfg(target_os = "macos")]
            if let Some(action) = id.strip_prefix(menu::EDIT) {
                view::with_front_window(app, |window| menu::edit(window, action));
                return;
            }
            if let Some(position) = id.strip_prefix(CHOICE).and_then(|position| position.parse().ok()) {
                if let Some(chosen) = CHOOSING.take() {
                    chosen(app, position);
                }
            } else if let Some(email) = id.strip_prefix(FROM) {
                actions::choose_sender(email);
            } else if let Some(target) = id.strip_prefix(MOVE) {
                actions::move_to(target.to_string());
            } else if let Some(label) = id.strip_prefix(LABEL) {
                let on = !view::current_labels().iter().any(|known| known == label);
                actions::set_label(label.to_string(), on);
            }
        }
    }
}
