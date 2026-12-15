//! What the long run does, each as a person would, and how it is put away again.

use crate::{
    App, Settings, Theme, composer, contacts, look, palette, preferences, print_dialog, search, settings, view,
};
use proton_core::{Service, model::MessageMeta};
use slint::{ComponentHandle, LogicalSize, Model};
use std::sync::Arc;

const FOLDERS: [&str; 10] =
    ["inbox", "starred", "drafts", "scheduled", "snoozed", "sent", "archive", "spam", "trash", "all"];
/// Searched for, beside a word from a subject in the inbox, whatever its script.
const WORDS: [&str; 4] = ["sale", "plan", "invoice", "report"];
const LETTERS: [&str; 4] = ["new", "reply", "replyAll", "forward"];
/// Mail acts the server refuses in a check, so that the refusal is driven too.
const MAIL_ACTS: [&str; 3] = ["star", "unread", "archive"];
/// Switches of this computer's own, each with how many places it has, and the settings page it is on.
const SWITCHES: [(&str, &str, u64); 8] = [
    ("appearance", "density", 2),
    ("appearance", "layout", 2),
    ("appearance", "mail-text", 3),
    ("appearance", "list-style", 2),
    ("appearance", "theme", 3),
    ("appearance", "close-to-tray", 2),
    ("privacy", "hide-private", 2),
    ("privacy", "mail-on-disk", 2),
];
/// What a rush does, many times over and faster than anyone clicks: through the mail, and from folder to folder.
pub const RUSHED: [Action; 4] = [Action::Step, Action::Scroll, Action::OpenMail, Action::Folder];

/// What the run does next, each as a person would.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Action {
    OpenMail,
    Step,
    Scroll,
    Folder,
    Category,
    Search,
    Settings,
    Letter,
    Preview,
    Palette,
    Contacts,
    Look,
    Zoom,
    Resize,
    Maximise,
    Reload,
    ShowImages,
    MailAct,
    Minimise,
    Hide,
    Switch,
    OtherEngine,
    /// The interface in another language: the menus, the tray and every word of the window are made again.
    Language,
    /// The search builder, a window of its own.
    Builder,
    /// The print dialog, with the mail on screen.
    Print,
    /// The window over the whole screen.
    FullScreen,
    /// A burst of `RUSHED` actions, one after another faster than anyone clicks (`soak.rs`).
    Rush,
}

/// How often each is chosen, against the others: what is done most with a mail client comes up most.
pub const WEIGHTS: [(Action, u32); 27] = [
    (Action::OpenMail, 12),
    (Action::Step, 8),
    (Action::Scroll, 6),
    (Action::Folder, 6),
    (Action::Category, 4),
    (Action::Search, 4),
    (Action::Settings, 5),
    (Action::Letter, 3),
    (Action::Preview, 2),
    (Action::Palette, 2),
    (Action::Contacts, 2),
    (Action::Look, 2),
    (Action::Zoom, 2),
    (Action::Resize, 3),
    (Action::Maximise, 2),
    (Action::Reload, 4),
    (Action::ShowImages, 2),
    (Action::MailAct, 2),
    (Action::Minimise, 3),
    (Action::Hide, 2),
    (Action::Switch, 4),
    (Action::OtherEngine, 2),
    (Action::Language, 2),
    (Action::Builder, 2),
    (Action::Print, 2),
    (Action::FullScreen, 1),
    (Action::Rush, 2),
];

impl Action {
    pub const fn name(self) -> &'static str {
        match self {
            Self::OpenMail => "OpenMail",
            Self::Step => "Step",
            Self::Scroll => "Scroll",
            Self::Folder => "Folder",
            Self::Category => "Category",
            Self::Search => "Search",
            Self::Settings => "Settings",
            Self::Letter => "Letter",
            Self::Preview => "Preview",
            Self::Palette => "Palette",
            Self::Contacts => "Contacts",
            Self::Look => "Look",
            Self::Zoom => "Zoom",
            Self::Resize => "Resize",
            Self::Maximise => "Maximise",
            Self::Reload => "Reload",
            Self::ShowImages => "ShowImages",
            Self::MailAct => "MailAct",
            Self::Minimise => "Minimise",
            Self::Hide => "Hide",
            Self::Switch => "Switch",
            Self::OtherEngine => "OtherEngine",
            Self::Language => "Language",
            Self::Builder => "Builder",
            Self::Print => "Print",
            Self::FullScreen => "FullScreen",
            Self::Rush => "Rush",
        }
    }
}

fn one_of<'a>(list: &[&'a str], pick: u64) -> &'a str {
    let Some(count) = u64::try_from(list.len()).ok().filter(|count| *count > 0) else { return "" };
    usize::try_from(pick % count).ok().and_then(|at| list.get(at)).copied().unwrap_or_default()
}

/// A word of a mail's subject to search for, in whatever script the mail is written.
fn subject_word(row: &MessageMeta) -> Option<&str> {
    row.subject.split_whitespace().find(|word| word.chars().count() >= 3)
}

/// Does `action`; true when it left something open for the next one to put away.
pub fn perform(service: &Arc<Service>, app: &App, rows: &[MessageMeta], action: Action, pick: u64) -> bool {
    match action {
        Action::OpenMail => {
            // A person opens a mail from the list shown, as a click does, and with none shown goes to the inbox. A row
            // of the inbox seen at the start, opened while a search or another folder was shown, asked Proton for a
            // message by a conversation's id.
            let shown = app.get_rows();
            let count = u64::try_from(shown.row_count()).unwrap_or(0);
            let row = usize::try_from(pick.checked_rem(count).unwrap_or(0)).ok().and_then(|at| shown.row_data(at));
            match row {
                Some(row) => app.invoke_open_mail(row.id),
                None if app.get_folder_id() != "inbox" => app.invoke_open_folder("inbox".into()),
                None => {}
            }
        }
        Action::Step => view::step(service, &app.as_weak(), if pick.is_multiple_of(2) { 1 } else { -1 }),
        Action::Scroll => crate::keyboard::scroll(app, if pick.is_multiple_of(2) { 1 } else { -1 }),
        Action::Folder => app.invoke_open_folder(one_of(&FOLDERS, pick).into()),
        // A tab of the inbox's categories, as a click picks one; elsewhere, the inbox, where the tabs are.
        Action::Category => {
            let tabs = app.get_category_tabs();
            let count = u64::try_from(tabs.row_count()).unwrap_or(0);
            let tab = usize::try_from(pick.checked_rem(count).unwrap_or(0)).ok().and_then(|at| tabs.row_data(at));
            match tab {
                Some(tab) if !app.get_category().is_empty() => app.invoke_category_chosen(tab.id),
                _ => app.invoke_open_folder("inbox".into()),
            }
        }
        Action::Search => {
            let from_inbox = rows.get(usize::try_from(pick / 2 % 64).unwrap_or(0)).and_then(subject_word);
            let word = if pick.is_multiple_of(2) { from_inbox.unwrap_or("sale") } else { one_of(&WORDS, pick) };
            app.set_query_text(word.into());
            app.invoke_search(word.into());
            return true;
        }
        Action::Settings => {
            let tabs: Vec<&str> = settings::tabs::all().map(|tab| tab.id).collect();
            settings::open(service, app, one_of(&tabs, pick));
            return true;
        }
        Action::Letter => {
            // A reply or a forward only with a mail on screen, as the keys and the palette offer them.
            let letter = Some(one_of(&LETTERS, pick)).filter(|letter| *letter == "new" || app.get_has_mail());
            app.invoke_compose(letter.unwrap_or("new").into());
            return true;
        }
        Action::Preview => {
            app.invoke_open_file(i32::from(pick.is_multiple_of(2)));
            return true;
        }
        Action::Palette => {
            palette::open(service, app);
            return true;
        }
        Action::Contacts => {
            contacts::open(service, app);
            return true;
        }
        Action::Look
        | Action::Zoom
        | Action::Resize
        | Action::Maximise
        | Action::Minimise
        | Action::Hide
        | Action::FullScreen => {
            return with_window(app, action, pick);
        }
        Action::Reload => app.invoke_reload(),
        Action::ShowImages => app.invoke_show_images(),
        Action::MailAct => app.invoke_act(one_of(&MAIL_ACTS, pick).into()),
        Action::Switch => {
            let at = usize::try_from(pick % 8).unwrap_or(0);
            let Some((page, switch, places)) = SWITCHES.get(at).copied() else { return false };
            settings::open(service, app, page);
            let place = i32::try_from(pick / 8 % places).unwrap_or(0);
            app.global::<Settings>().invoke_event(switch.into(), 0, place);
            return true;
        }
        // The system's web view draws the mail on screen, and goes again with the next action.
        Action::OtherEngine => {
            choose_engine(service, app, 0);
            return true;
        }
        Action::Language | Action::Builder | Action::Print => {
            return elsewhere(service, app, action, pick);
        }
        // `soak.rs` takes the burst on from here.
        Action::Rush => {}
    }
    false
}

/// What changes the window itself: its look, its size and where it is.
fn with_window(app: &App, action: Action, pick: u64) -> bool {
    let window = app.window();
    match action {
        Action::Look => {
            let theme = app.global::<Theme>();
            theme.set_choice(i32::try_from(pick % 3).unwrap_or(0));
            theme.set_palette(i32::try_from((pick / 3) % 6).unwrap_or(0));
        }
        Action::Zoom => {
            let zoom = look::ZOOMS.get(usize::try_from(pick % 5).unwrap_or(1)).copied().unwrap_or(100);
            preferences::change(|chosen| chosen.zoom = zoom);
            look::apply_zoom(app);
        }
        Action::Resize => {
            let width = 900.0 + crate::numbers::float_of(usize::try_from(pick % 700).unwrap_or(0));
            let height = 580.0 + crate::numbers::float_of(usize::try_from((pick / 700) % 420).unwrap_or(0));
            window.set_maximized(false);
            window.set_size(LogicalSize::new(width, height));
        }
        Action::Maximise => window.set_maximized(!window.is_maximized()),
        Action::Minimise => {
            window.set_minimized(true);
            return true;
        }
        // As closing it into the tray does, and the tray or the Dock brings it back.
        Action::Hide => {
            drop(app.hide());
            return true;
        }
        Action::FullScreen => {
            window.set_fullscreen(true);
            return true;
        }
        _ => {}
    }
    false
}

/// What opens beside the mail, and the language of it all.
fn elsewhere(service: &Arc<Service>, app: &App, action: Action, pick: u64) -> bool {
    match action {
        Action::Language => {
            let offered: Vec<&str> = settings::languages().into_iter().map(|(code, _)| code).collect();
            settings::choose_language(app, one_of(&offered, pick));
        }
        Action::Builder => {
            app.invoke_builder_requested();
        }
        // Offered only with a mail on screen or several chosen; otherwise nothing opens.
        Action::Print => {
            print_dialog::open(service, app);
        }
        _ => return false,
    }
    true
}

/// On the settings page, as a person does it: the mail open before is drawn again once the settings close.
fn choose_engine(service: &Arc<Service>, app: &App, engine: i32) {
    settings::open(service, app, "appearance");
    app.global::<Settings>().invoke_event("mail-engine".into(), 0, engine);
    app.global::<Settings>().invoke_back();
}

/// Whether the windowing system has the window minimised, in words for the journal: what the toolkit keeps of it is
/// its own copy, which may lag behind.
pub fn minimised_on_screen(app: &App) -> &'static str {
    use slint::winit_030::WinitWindowAccessor as _;
    match app.window().with_winit_window(slint::winit_030::winit::window::Window::is_minimized).flatten() {
        Some(true) => "minimised",
        Some(false) => "not minimised",
        None => "nothing",
    }
}

/// What the previous action left open goes, as a person would close it.
pub fn put_away(app: &App, open: Action) {
    match open {
        Action::Search => {
            app.set_query_text("".into());
            app.invoke_search("".into());
        }
        Action::Settings | Action::Switch => app.global::<Settings>().invoke_back(),
        Action::Minimise => {
            log::debug!(
                "the long run brings the window back: the system says {}, the toolkit minimised {}",
                minimised_on_screen(app),
                app.window().is_minimized()
            );
            app.window().set_minimized(false);
        }
        Action::Hide => drop(app.show()),
        Action::OtherEngine => {
            if let Some(service) = crate::actions::service() {
                choose_engine(&service, app, 1);
            }
        }
        Action::Letter => composer::abandon(),
        Action::Preview => crate::preview::close(),
        Action::Palette => {
            if let Some(service) = crate::actions::service() {
                palette::open(&service, app);
            }
        }
        Action::Contacts => contacts::close(),
        // The system's language, as before the run.
        Action::Language => settings::choose_language(app, ""),
        Action::Builder => search::close_builder(),
        Action::Print => print_dialog::close(),
        Action::FullScreen => app.window().set_fullscreen(false),
        _ => {}
    }
}

#[cfg(test)]
mod tests;
