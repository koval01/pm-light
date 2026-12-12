use super::*;

#[test]
fn a_mail_left_before_its_pictures_came_is_not_shown_by_them() {
    WAITING.set(Some("<p>a mail</p>".into()));
    mail_view::set_visible(false);
    assert!(!still_waiting(), "the mail left would be shown in the next one's place");
}

#[test]
fn a_mail_that_waited_is_shown_once() {
    WAITING.set(Some("<p>a mail</p>".into()));
    assert!(still_waiting());
    assert!(!still_waiting());
}

#[test]
fn pictures_of_a_mail_already_left_do_not_put_it_back() {
    assert!(on_screen(Some("a"), false, "a"));
    assert!(!on_screen(Some("b"), false, "a"), "one mail's text would stand under another's heading");
    assert!(!on_screen(Some("a"), true, "a"), "another mail is being opened");
    assert!(!on_screen(None, false, "a"), "no mail is open");
}
