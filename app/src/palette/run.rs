//! What a command chosen in the palette does.

use super::Run;
use crate::{App, actions, auth, contacts, look, preferences, print_dialog, settings, view};
use pm_light_core::Service;
use std::sync::Arc;

pub(super) fn run(service: &Arc<Service>, app: &App, what: Run) {
    if auth::refuses(app, "a command") {
        return;
    }
    match what {
        Run::Compose(mode) => app.invoke_compose(mode.into()),
        Run::Save(index) => app.invoke_save_file(index),
        Run::Open(id) => app.invoke_open_mail(id.into()),
        Run::Images => {
            if app.get_images_held() {
                app.invoke_show_images();
            }
        }
        Run::Info(mode) => view::open_info(mode),
        Run::Print => print_dialog::open(service, app),
        Run::Move(target) => actions::move_to(target),
        Run::Label(label, on) => actions::set_label(label, on),
        Run::Go(folder) => {
            app.invoke_pulse();
            app.invoke_open_folder(folder.into());
        }
        Run::OnlyUnread => {
            app.set_only_unread(!app.get_only_unread());
            app.invoke_filters_changed();
        }
        Run::OnlyFiles => {
            app.set_only_files(!app.get_only_files());
            app.invoke_filters_changed();
        }
        Run::Contacts => contacts::open(service, app),
        Run::Help => settings::open(service, app, "keyboard"),
        Run::Settings(tab) => settings::open(service, app, tab),
        Run::Theme(theme) => {
            preferences::change(|preferences| preferences.theme = theme);
            look::apply(app);
        }
        Run::Language(code) => settings::choose_language(app, code),
        Run::SignOut => auth::ask_to_sign_out(service, app),
    }
}
