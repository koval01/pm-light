use super::*;

#[test]
fn without_an_icon_only_the_dock_brings_a_window_back() {
    assert_eq!(brings_back(), cfg!(target_os = "macos"));
}

#[test]
fn builds_plain_and_marked_choice_entries() {
    let options = [String::from("System"), String::from("English"), String::from("Deutsch")];
    assert_eq!(
        plain_choices(&options),
        vec![Entry::item("choice:0", "System"), Entry::item("choice:1", "English"), Entry::item("choice:2", "Deutsch"),]
    );
    assert_eq!(
        marked_choices(&options, Some(1)),
        vec![
            Entry::tick("choice:0", "System", false),
            Entry::tick("choice:1", "English", true),
            Entry::tick("choice:2", "Deutsch", false),
        ]
    );
    assert_eq!(
        marked_choices(&options, None),
        vec![
            Entry::tick("choice:0", "System", false),
            Entry::tick("choice:1", "English", false),
            Entry::tick("choice:2", "Deutsch", false),
        ]
    );
}
