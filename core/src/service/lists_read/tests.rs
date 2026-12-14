//! Tests for when a list read a moment ago stands.

use super::{ListsRead, STANDS_FOR};
use std::time::{Duration, Instant};

#[test]
fn a_list_stands_a_moment_and_no_longer() {
    let start = Instant::now();
    let mut lists = ListsRead::default();
    lists.note("inbox", start, 0);
    assert!(lists.stands("inbox", start, 0));
    assert!(lists.stands("inbox", start + STANDS_FOR.saturating_sub(Duration::from_millis(1)), 0));
    assert!(!lists.stands("inbox", start + STANDS_FOR, 0));
}

#[test]
fn a_change_asked_since_the_reading_ends_it() {
    let start = Instant::now();
    let mut lists = ListsRead::default();
    lists.note("inbox", start, 3);
    assert!(!lists.stands("inbox", start, 4));
}

#[test]
fn only_the_place_read_stands() {
    let start = Instant::now();
    let mut lists = ListsRead::default();
    lists.note("inbox", start, 0);
    assert!(!lists.stands("trash", start, 0));
    assert!(!lists.stands("inbox#21", start, 0));
}

#[test]
fn forgetting_ends_every_list() {
    let start = Instant::now();
    let mut lists = ListsRead::default();
    lists.note("inbox", start, 0);
    lists.note("trash", start, 0);
    lists.forget();
    assert!(!lists.stands("inbox", start, 0));
    assert!(!lists.stands("trash", start, 0));
}

#[test]
fn old_readings_are_let_go_as_new_ones_come() {
    let start = Instant::now();
    let mut lists = ListsRead::default();
    lists.note("inbox", start, 0);
    lists.note("trash", start + STANDS_FOR, 0);
    assert_eq!(lists.read.len(), 1);
    assert!(lists.stands("trash", start + STANDS_FOR, 0));
}
