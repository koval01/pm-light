use super::{Whose, bodies, is_bundled, title_for};
use pm_light_core::model::Arrived;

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

fn arrived(sender: &str, subject: &str) -> Arrived {
    Arrived { sender: sender.to_string(), subject: subject.to_string() }
}

#[test]
fn each_letter_known_has_a_notification_and_the_others_are_counted() {
    assert_eq!(bodies(&[], "New messages: 5", false), ["New messages: 5"]);
    let two = [arrived("Ann", "Lunch"), arrived("Bob", "")];
    assert_eq!(bodies(&two, "New messages: 2", false), ["Ann\nLunch", "Bob"]);
}

#[test]
fn a_subject_puts_no_tags_into_a_notification_that_reads_them() {
    let hostile = [arrived("<b>Bank</b>", "<a href=\"https://example.com\">Sign in</a> & pay")];
    let tagged = "&lt;b&gt;Bank&lt;/b&gt;\n&lt;a href=\"https://example.com\"&gt;Sign in&lt;/a&gt; &amp; pay";
    assert_eq!(bodies(&hostile, "", true), [tagged]);
    let plain = "<b>Bank</b>\n<a href=\"https://example.com\">Sign in</a> & pay";
    assert_eq!(bodies(&hostile, "", false), [plain], "macOS and Windows show the text as it is");
}
