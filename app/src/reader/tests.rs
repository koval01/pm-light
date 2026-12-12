use super::*;

fn person(name: Option<&str>, email: &str) -> Address {
    Address { name: name.map(str::to_string), email: email.to_string() }
}

#[test]
fn a_long_list_of_people_says_how_many_are_left() {
    let list: Vec<Address> = (0..7).map(|at| person(None, &format!("p{at}@x.org"))).collect();
    let (_, left) = people(&list);
    assert_eq!(left, 3);
    let (_, left) = people(&list[..2]);
    assert_eq!(left, 0);
}

#[test]
fn a_name_stands_for_the_address_but_the_address_is_what_is_kept() {
    use slint::Model;
    let (rows, _) = people(&[person(Some("Ann"), "ann@x.org"), person(None, "bob@x.org")]);
    let first = rows.row_data(0).unwrap_or_default();
    assert_eq!(first.text, "Ann");
    assert_eq!(first.email, "ann@x.org");
    assert_eq!(rows.row_data(1).unwrap_or_default().text, "bob@x.org");
}

fn conversation(open: &str) -> ModelRc<ThreadRow> {
    let rows = ["a", "b", "c"].map(|id| ThreadRow { id: id.into(), current: id == open, ..ThreadRow::default() });
    ModelRc::from(Rc::new(VecModel::from(rows.to_vec())))
}

fn marked(thread: &ModelRc<ThreadRow>) -> Vec<String> {
    thread.iter().filter(|row| row.current).map(|row| row.id.to_string()).collect()
}

#[test]
fn a_mail_chosen_in_the_conversation_is_the_one_marked() {
    let thread = conversation("a");
    assert!(mark_current(&thread, "c"));
    assert_eq!(marked(&thread), ["c"]);
}

#[test]
fn a_mail_from_elsewhere_is_not_of_the_conversation() {
    let thread = conversation("a");
    assert!(!mark_current(&thread, "z"));
    assert_eq!(marked(&thread), ["a"]);
    assert!(!mark_current(&ModelRc::default(), ""), "no conversation holds nothing");
}
