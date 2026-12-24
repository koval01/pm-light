use super::*;
use objc2::sel;

#[test]
fn a_notification_carries_the_account_it_is_about() {
    let about = request("New mail: ann@example.com", "New messages: 2", Some("0123456789abcdef"));
    assert_eq!(slot_of(&about).as_deref(), Some("0123456789abcdef"));
    assert_eq!(about.content().title().to_string(), "New mail: ann@example.com");
    assert_eq!(about.content().body().to_string(), "New messages: 2");
    assert_eq!(slot_of(&request("New mail", "New messages: 2", None)), None);
}

#[test]
fn a_later_notification_does_not_take_the_place_of_the_one_before() {
    let one = request("New mail", "New messages: 1", Some("first")).identifier();
    std::thread::sleep(std::time::Duration::from_millis(1));
    assert_ne!(one, request("New mail", "New messages: 1", Some("first")).identifier());
}

/// The system asks the delegate by these names: with one misspelt a press would be lost without a word.
#[test]
fn the_system_finds_what_it_calls_on_a_press() {
    let presses = Presses::new();
    let pressed = sel!(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:);
    let shown = sel!(userNotificationCenter:willPresentNotification:withCompletionHandler:);
    assert!(presses.respondsToSelector(pressed) && presses.respondsToSelector(shown));
}
