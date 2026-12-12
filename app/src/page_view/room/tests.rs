use super::*;
use std::{cell::Cell, sync::mpsc, thread, time::Duration};

const SOON: Duration = Duration::from_millis(20);

#[test]
fn a_thread_tidies_up_once_it_is_quiet_and_goes_on() {
    let (asks, taken) = mpsc::channel();
    let tidied = Cell::new(0);
    let asking = thread::spawn(move || {
        thread::sleep(SOON * 10);
        asks.send(7).unwrap();
    });
    assert_eq!(next(&taken, SOON, || tidied.set(tidied.get() + 1)), Some(7));
    assert_eq!(tidied.get(), 1, "what it had freed stays with it for good");
    asking.join().unwrap();
}

#[test]
fn a_busy_thread_is_not_held_up_by_tidying() {
    let (asks, taken) = mpsc::channel();
    asks.send(1).unwrap();
    assert_eq!(next(&taken, Duration::from_secs(60), || panic!("tidied between two asks")), Some(1));
}

#[test]
fn a_thread_let_go_ends() {
    let (asks, taken) = mpsc::channel::<u8>();
    drop(asks);
    assert_eq!(next(&taken, Duration::from_secs(60), || ()), None);
}

#[test]
fn a_band_keeps_its_colours_in_their_places() {
    let band = opaque(&[1, 2, 3, 255, 4, 5, 6, 255, 7, 8, 9, 255, 10, 11, 12, 255], 2, 2);
    assert_eq!((band.width(), band.height()), (2, 2));
    assert_eq!(band.as_bytes(), &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]);
}

#[test]
fn a_band_cut_short_is_not_read_past_its_end() {
    let band = opaque(&[1, 2, 3, 255, 4, 5], 2, 1);
    assert_eq!(band.as_bytes(), &[1, 2, 3, 0, 0, 0]);
}
