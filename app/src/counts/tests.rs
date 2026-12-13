use super::*;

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
