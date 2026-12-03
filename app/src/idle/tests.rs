use super::*;

const SECOND: Duration = Duration::from_secs(1);

#[test]
fn input_seen_by_either_measure_counts() {
    assert_eq!(shorter(Some(5 * SECOND), Some(9 * SECOND)), Some(5 * SECOND));
    assert_eq!(shorter(Some(9 * SECOND), Some(5 * SECOND)), Some(5 * SECOND));
    assert_eq!(shorter(None, Some(5 * SECOND)), Some(5 * SECOND));
    assert_eq!(shorter(Some(5 * SECOND), None), Some(5 * SECOND));
    assert_eq!(shorter(None, None), None);
}

#[test]
fn the_systems_seconds_are_read_and_nonsense_is_nothing() {
    assert_eq!(from_seconds(90.5), Some(Duration::from_millis(90_500)));
    assert_eq!(from_seconds(0.0), Some(Duration::ZERO));
    assert_eq!(from_seconds(-1.0), None);
    assert_eq!(from_seconds(f64::NAN), None);
    assert_eq!(from_seconds(f64::INFINITY), None);
}

#[test]
fn ticks_are_counted_across_the_counters_wrap() {
    assert_eq!(between_ticks(1_000, 4_000), 3 * SECOND);
    assert_eq!(between_ticks(u32::MAX - 999, 2_000), 3 * SECOND);
    assert_eq!(between_ticks(7, 7), Duration::ZERO);
}

#[test]
fn input_to_the_window_starts_the_count_again() {
    touched();
    let since = since_last_input().unwrap();
    assert!(since < 5 * SECOND, "{since:?}");
}

/// On a machine with a session, the system answers, and with a time no longer than the machine has run.
#[cfg(any(target_os = "macos", windows))]
#[test]
fn the_system_says_how_long_since_the_last_input() {
    let since = system::since_last_input().unwrap();
    assert!(since < Duration::from_hours(400 * 24), "{since:?}");
}
