use super::*;

const MINUTE: Duration = Duration::from_secs(60);

#[test]
fn a_focused_window_stays_open_while_someone_uses_it() {
    assert!(!is_due(5, None, Duration::ZERO, Some(4 * MINUTE)));
    assert!(!is_due(5, None, Duration::ZERO, None));
}

#[test]
fn a_focused_window_left_alone_locks() {
    assert!(is_due(5, None, Duration::ZERO, Some(5 * MINUTE)));
    assert!(is_due(5, None, Duration::ZERO, Some(60 * MINUTE)));
}

#[test]
fn a_long_sleep_locks_even_a_focused_window() {
    assert!(is_due(5, None, 6 * MINUTE, Some(Duration::ZERO)));
}

#[test]
fn nothing_locks_when_the_setting_is_off() {
    assert!(!is_due(0, Some(600 * MINUTE), 600 * MINUTE, Some(600 * MINUTE)));
}

#[test]
fn leaving_the_window_counts() {
    assert!(is_due(5, Some(5 * MINUTE), Duration::ZERO, Some(Duration::ZERO)));
    assert!(!is_due(5, Some(4 * MINUTE), Duration::ZERO, Some(Duration::ZERO)));
}
