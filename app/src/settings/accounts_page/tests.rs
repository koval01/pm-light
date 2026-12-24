use super::*;
use slint::VecModel;
use std::rc::Rc;

fn one(slot: &str, name: &str, email: &str) -> Listed {
    Listed { slot: slot.into(), name: name.into(), email: email.into(), ..Listed::default() }
}

fn few() -> Vec<Listed> {
    vec![
        one("a", "Ann Example", "ann@example.com"),
        one("b", "", "bob@sample.org"),
        one("c", "Carol", "work@example.com"),
    ]
}

#[test]
fn an_account_is_found_by_its_name_or_its_address() {
    let slots = |wanted: &str| found(few(), wanted).into_iter().map(|one| one.slot).collect::<Vec<_>>();
    assert_eq!(slots(""), ["a", "b", "c"]);
    assert_eq!(slots(" CAROL "), ["c"]);
    assert_eq!(slots("sample"), ["b"]);
    assert_eq!(slots("example"), ["a", "c"]);
    assert!(slots("nobody").is_empty());
}

#[test]
fn the_question_names_who_leaves_and_keeps_covered_addresses_to_itself() {
    let more = |rest: usize| format!("+{rest}");
    let open = named(&few(), false, more);
    assert_eq!(open, "Ann Example (ann@example.com)\nbob@sample.org\nCarol (work@example.com)");
    // With no name there is only the address to tell the account by.
    assert_eq!(named(&few(), true, more), "Ann Example\nbob@sample.org\nCarol");
}

#[test]
fn a_long_question_says_how_many_more_there_are() {
    let many: Vec<Listed> = (0..30).map(|n| one(&n.to_string(), &format!("N{n}"), "n@example.com")).collect();
    let text = named(&many, true, |rest| format!("+{rest}"));
    assert_eq!(text.lines().count(), NAMED + 1);
    assert!(text.ends_with("\n+22"));
    let just = named(&many[..NAMED], true, |rest| format!("+{rest}"));
    assert_eq!(just.lines().count(), NAMED);
}

#[test]
fn a_row_carries_what_its_account_is() {
    let pinned = Listed { pinned: true, open: true, unread: Some(1200), ..one("a", "Ann Example", "ann@example.com") };
    let drawn = row(&pinned, true);
    assert_eq!((drawn.id.as_str(), drawn.tag.as_str(), drawn.value.as_str()), ("account:a", "AE", "999+"));
    assert!(drawn.on && drawn.ghost && drawn.selected == 1);
    let plain = row(&one("b", "", "bob@sample.org"), false);
    assert_eq!(plain.value, "");
    assert!(!plain.on && !plain.ghost && plain.selected == 0);
}

/// Chosen again, an account is let go. One test holds the choice, for it is the whole program's.
#[test]
fn a_second_press_takes_the_choice_back() {
    CHOSEN.lock().clear();
    choose("a");
    choose("b");
    choose("a");
    assert_eq!(*CHOSEN.lock(), ["b"]);
}

/// The list was put in the new order, and the old one stayed lit above it.
#[test]
fn the_order_chosen_is_the_one_lit() {
    let orders = ["recent", "name", "unread"].map(str::to_string).to_vec();
    let search = SettingsRow { value: "ann".into(), ..field(SEARCH, "", "") };
    let sections = ModelRc::from(Rc::new(VecModel::from(vec![
        plain(vec![note("about"), segmented(ORDER, "", orders, 0), search]),
        section(LIST, "", "", vec![row(&one("a", "Ann Example", "ann@example.com"), false)]),
    ])));
    light(&sections, 2);
    let rows = sections.row_data(0).expect("the first section").rows;
    assert_eq!(rows.iter().map(|row| row.selected).collect::<Vec<_>>(), [0, 2, 0]);
    assert_eq!(rows.row_data(2).expect("the search").value, "ann", "what is searched for stays");
    let list = sections.row_data(1).expect("the list").rows;
    assert_eq!(list.row_data(0).expect("an account").selected, 0);
}
