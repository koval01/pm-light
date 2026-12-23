use super::{Whose, is_bundled, title_for};

#[test]
fn only_a_program_inside_an_app_bundle_asks_the_notification_centre() {
    assert!(is_bundled("/Applications/PM Light.app"));
    assert!(is_bundled("/Users/a/target/native/PM Light.APP"));
    assert!(!is_bundled("/Users/a/proton-mail/target/native"));
    assert!(!is_bundled("/Users/a/proton-mail/target/debug/"));
    assert!(!is_bundled(""));
}

#[test]
fn a_notification_names_the_account_only_where_there_are_several() {
    let whose = |email: &str| Whose { slot: "first".to_string(), email: email.to_string() };
    assert_eq!(title_for("New mail", None), "New mail");
    assert_eq!(title_for("New mail", Some(&whose("ann@example.com"))), "New mail: ann@example.com");
    assert_eq!(title_for("New mail", Some(&whose(""))), "New mail", "an address not known");
}
