use super::*;
use slint::{
    PlatformError, VecModel,
    platform::{
        Platform, WindowAdapter,
        software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
    },
};
use std::rc::Rc;

struct Headless;

impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        Ok(MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer))
    }
}

fn folder(id: &str, unread: i32) -> FolderRow {
    FolderRow { id: id.into(), unread, ..FolderRow::default() }
}

fn tabs() -> impl Iterator<Item = CategoryTab> {
    [("24", 0), ("25", 560)].into_iter().map(|(id, unread)| CategoryTab {
        id: id.into(),
        unread,
        ..CategoryTab::default()
    })
}

#[test]
fn the_heading_counts_what_is_listed_under_it() {
    let inbox = folder("inbox", 581);
    assert_eq!(listed_unread(&inbox, "24", tabs()), 0);
    assert_eq!(listed_unread(&inbox, "25", tabs()), 560);
}

#[test]
fn the_folder_is_counted_where_no_tab_is_open() {
    let inbox = folder("inbox", 581);
    assert_eq!(listed_unread(&inbox, "", tabs()), 581, "one list, or a search");
    assert_eq!(listed_unread(&inbox, "26", tabs()), 581, "a tab that is not there");
    assert_eq!(listed_unread(&inbox, "24", std::iter::empty()), 581, "before the tabs have come");
    assert_eq!(listed_unread(&folder("spam", 4), "24", tabs()), 4, "another folder, the tab not yet let go");
}

/// Another account was opened from the trash of the one before: the inbox stood under the trash's name, and the button
/// over its mail offered to delete it for good.
#[test]
fn the_next_mailbox_begins_at_its_inbox() {
    slint::platform::set_platform(Box::new(Headless)).expect("one platform for this test");
    let app = App::new().expect("the window");
    app.set_folder_id("trash".into());
    app.set_folder_title("Receipts".into());
    app.set_category("25".into());
    app.set_category_tabs(ModelRc::from(Rc::new(VecModel::from_iter(tabs()))));
    app.set_only_unread(true);
    app.set_only_files(true);
    app.set_folder_unread(7);
    begin_at_the_inbox(&app);
    assert_eq!((app.get_folder_id().as_str(), app.get_folder_title().as_str()), ("inbox", ""));
    assert_eq!((app.get_category().as_str(), app.get_category_tabs().row_count()), ("", 0));
    assert!(!app.get_only_unread() && !app.get_only_files(), "the core filters nothing yet");
    assert_eq!(app.get_folder_unread(), 0);
}
