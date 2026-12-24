//! The counts the window shows: each folder's unread mail, the inbox's in the Dock and the tray, and each category's
//! on its tab. They all come from one answer of Proton's, and are drawn together from it.

use crate::{App, CategoryTab, FolderRow, categories};
use pm_light_core::model::Counts;
use slint::{Model, ModelRc, SharedString};

/// The unread mail of what the list shows: the open tab's where the inbox is shown by category, for the folder's own
/// count above a tab with nothing unread looked as if mail were missing.
fn listed_unread(folder: &FolderRow, category: &str, mut tabs: impl Iterator<Item = CategoryTab>) -> i32 {
    let tab = (folder.id == "inbox").then(|| tabs.find(|tab| tab.id == category)).flatten();
    tab.map_or(folder.unread, |tab| tab.unread)
}

/// What the heading above the list says is about what is listed under it, whichever folder or tab that is.
pub fn show_listed_unread(app: &App) {
    let open = app.get_folders().iter().find(|folder| folder.active);
    let unread = open.map_or(0, |folder| listed_unread(&folder, &app.get_category(), app.get_category_tabs().iter()));
    app.set_folder_unread(unread);
}

/// The mail not yet read in the inbox, in the one place it is shown from: the window, the Dock and the tray together.
/// Two ways set it, the folders at the start and the list after it, and the badge once followed only a third.
fn show_inbox_unread(app: &App, unread: u64) {
    app.set_inbox_unread(i32::try_from(unread).unwrap_or(i32::MAX));
    show_total(app);
}

/// The Dock and the tray count every account: the inbox on screen, and those of the others by their last check.
pub fn show_total(app: &App) {
    let here = u64::try_from(app.get_inbox_unread()).unwrap_or(0);
    crate::tray::show_unread(app, here.saturating_add(crate::accounts::unread_beside()));
}

/// The mailbox went from the window, and with it its count and the place in it.
pub fn forget(app: &App) {
    show_inbox_unread(app, 0);
    begin_at_the_inbox(app);
}

/// Where every mailbox opens. With the folder left from the one before, the inbox stood under its name, and the buttons
/// over the mail were that folder's: in the trash, one that deletes for good.
fn begin_at_the_inbox(app: &App) {
    app.set_folder_id(crate::auth::FIRST_FOLDER.into());
    app.set_folder_title(SharedString::new());
    app.set_category(SharedString::new());
    app.set_category_tabs(ModelRc::default());
    app.set_only_unread(false);
    app.set_only_files(false);
    app.set_folder_unread(0);
}

/// Every count the window shows, and the Dock and the tray with them: a count taken by the list itself, after a mail
/// was read, leaves the background check nothing new to report, and the badge kept the old number.
pub fn show(app: &App, counts: &Counts) {
    let unread = |id: &str| counts.get(id).map_or(0, |count| i32::try_from(count.unread).unwrap_or(i32::MAX));
    show_inbox_unread(app, counts.get("inbox").map_or(0, |count| count.unread));
    let folders = app.get_folders();
    for index in 0..folders.row_count() {
        if let Some(mut folder) = folders.row_data(index) {
            let now = unread(folder.id.as_str());
            if folder.unread != now {
                folder.unread = now;
                folders.set_row_data(index, folder);
            }
        }
    }
    categories::show_counts(app, counts);
    show_listed_unread(app);
}

#[cfg(test)]
mod tests;
