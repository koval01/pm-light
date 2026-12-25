use super::*;

fn readings() -> Readings {
    let mut readings = Readings { doing: "Scroll", ..Readings::default() };
    // The longest first: an order of its own would hide a longest that is only the last, and a list never sorted.
    for wait in (1..=99).rev() {
        readings.waited(Duration::from_millis(wait));
    }
    readings.doing = "Folder";
    readings.waited(Duration::from_millis(2500));
    readings
}

#[test]
fn a_long_wait_is_counted_and_laid_to_what_was_being_done() {
    let report = readings().report();
    for line in [
        "waits asked=100",
        "waits half ms=50",
        "waits most ms=99",
        "waits longest ms=2500",
        "waits over 100 ms=1",
        "waits over 500 ms=1",
        "waits over 2000 ms=1",
        "longest wait Scroll=99",
        "longest wait Folder=2500",
    ] {
        assert!(report.lines().any(|found| found == line), "{line} is not in\n{report}");
    }
}

#[test]
fn a_peak_between_two_minutes_is_kept() {
    let mut readings = Readings { doing: "Scroll", ..Readings::default() };
    for megabytes in [60, 340, 61] {
        readings.weighed(megabytes);
    }
    readings.minute();
    readings.doing = "Folder";
    readings.weighed(62);
    readings.minute();
    let report = readings.report();
    assert!(report.contains("peak memory MB=340,62\n"), "{report}");
    assert!(report.contains("highest memory Scroll=340\n"), "{report}");
}

#[test]
fn pages_of_files_are_told_where_the_system_knows_them() {
    let readings = Readings { of_files: vec![120, 134], ..Readings::default() };
    assert!(readings.report().contains("pages of files MB=120,134\n"));
    assert!(!Readings::default().report().contains("pages of files"));
}

#[test]
fn the_time_of_a_process_that_ended_still_counts() {
    let mut readings = Readings::default();
    readings.spent.extend([(1, 500), (2, 300)]);
    readings.minute();
    // The second ended, the first went on, a third began.
    readings.spent.extend([(1, 900), (3, 50)]);
    readings.minute();
    assert_eq!(readings.spent_by_minute, [800, 450]);
    assert_eq!(readings.total(), 1250);
}

#[test]
fn only_what_passed_between_two_readings_counts() {
    assert_eq!(spent_between(&[(1, 500), (2, 300)], &[(1, 520), (3, 10)]), 30);
    assert_eq!(spent_between(&[], &[]), 0);
}

#[test]
fn nothing_read_is_no_report_of_a_fault() {
    let report = Readings::default().report();
    assert!(report.contains("waits longest ms=0") && report.contains("peak memory MB=\n"), "{report}");
}

/// The system's own figure, on whatever system runs the test: work shows in it, and in milliseconds.
#[test]
fn the_processors_time_grows_with_work() {
    let own = std::process::id();
    let mut clock = Clock::default();
    let before = clock.read();
    assert!(before.iter().any(|(pid, _)| *pid == own), "this process is not among those read");
    let (started, mut sum) = (Instant::now(), 0_u64);
    while started.elapsed() < Duration::from_millis(400) {
        sum = std::hint::black_box(sum.wrapping_mul(31).wrapping_add(7));
    }
    let spent = spent_between(&before, &clock.read());
    // Other tests of this process run beside it, on as many threads as there are cores.
    assert!((150..60_000).contains(&spent), "{spent} ms");
}
