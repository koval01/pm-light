use super::*;

fn at(x: i32, y: i32) -> WindowPlace {
    WindowPlace { x, y, width: 800, height: 600, ..WindowPlace::default() }
}

#[test]
fn a_place_on_a_display_is_kept() {
    assert!(is_on(&at(100, 100), (0, 0, 1920, 1080)));
    assert!(is_on(&at(2000, 100), (1920, 0, 1920, 1080)));
    assert!(is_on(&at(-500, 100), (-1920, 0, 1920, 1080)));
}

#[test]
fn a_place_on_a_display_that_is_gone_is_not() {
    assert!(!is_on(&at(4000, 100), (0, 0, 1920, 1080)));
    assert!(!is_on(&at(100, 3000), (0, 0, 1920, 1080)));
}

#[test]
fn a_window_needs_some_of_itself_on_the_display() {
    assert!(!is_on(&at(1900, 100), (0, 0, 1920, 1080)));
    assert!(!is_on(&at(100, -10), (0, 0, 1920, 1080)));
}

const SCREEN: Frame = Frame { x: 0, y: 0, width: 1024, height: 768 };

fn window(x: i32, y: i32, width: u32, height: u32) -> Frame {
    // A frame 16 wider and 39 taller than its content: borders and a title bar.
    Frame { x, y, width: width + 16, height: height + 39 }
}

#[test]
fn a_window_wholly_on_its_display_stays() {
    let outer = window(50, 50, 900, 580);
    assert_eq!(fitted(Frame { width: 1920, height: 1080, ..SCREEN }, outer, (900, 580), (900, 580), 80), None);
}

#[test]
fn a_window_larger_than_a_small_display_shrinks_and_is_centred() {
    let outer = window(112, 100, 1280, 820);
    let frame = fitted(SCREEN, outer, (1280, 820), (900, 580), 80).unwrap();
    assert_eq!((frame.width, frame.height), (1008, 649), "the room left, less the frame");
    assert_eq!(frame.x, 0);
    assert_eq!(frame.y, 0);
    assert!(frame.x + i32::try_from(frame.width + 16).unwrap() <= 1024);
    assert!(frame.y + i32::try_from(frame.height + 39).unwrap() <= 768 - 80);
}

#[test]
fn a_window_partly_off_its_display_comes_back_whole() {
    let outer = window(1500, 300, 900, 580);
    let frame = fitted(Frame { width: 1920, height: 1080, ..SCREEN }, outer, (900, 580), (900, 580), 80).unwrap();
    assert_eq!((frame.width, frame.height), (900, 580), "it fits, so it keeps its size");
    assert_eq!((frame.x, frame.y), ((1920 - 916) / 2, (1000 - 619) / 2));
}

#[test]
fn a_display_smaller_than_the_least_size_keeps_the_least_size() {
    let outer = window(0, 0, 1280, 820);
    let frame = fitted(Frame { width: 800, height: 600, ..SCREEN }, outer, (1280, 820), (900, 580), 80).unwrap();
    assert_eq!((frame.width, frame.height), (900, 580));
    assert_eq!((frame.x, frame.y), (0, 0));
}

#[test]
fn a_second_display_is_measured_from_its_own_corner() {
    let display = Frame { x: 1920, y: 0, width: 1024, height: 768 };
    let frame = fitted(display, window(2000, 100, 1280, 820), (1280, 820), (900, 580), 80).unwrap();
    assert_eq!(frame.x, 1920);
}

/// What the system says of a window that fills the display.
fn filling(maximised: bool, full_screen: bool) -> WindowPlace {
    WindowPlace { x: 0, y: 0, width: 1920, height: 1080, maximised, full_screen }
}

#[test]
fn a_maximised_window_keeps_the_place_it_had() {
    let place = kept(Some(at(100, 100)), filling(true, false), false).unwrap();
    assert_eq!(place, WindowPlace { maximised: true, ..at(100, 100) });
    assert_eq!(kept(Some(place), at(50, 60), false), Some(at(50, 60)), "and is an ordinary one again afterwards");
}

#[test]
fn full_screen_keeps_the_place_and_whether_the_window_was_maximised() {
    let ordinary = kept(Some(at(100, 100)), filling(true, true), false).unwrap();
    assert_eq!(ordinary, WindowPlace { full_screen: true, ..at(100, 100) }, "macOS calls full screen maximised too");
    let maximised = WindowPlace { maximised: true, ..at(100, 100) };
    let place = kept(Some(maximised), filling(false, true), false).unwrap();
    assert_eq!(place, WindowPlace { full_screen: true, ..maximised });
    assert_eq!(kept(Some(place), filling(true, false), false), Some(maximised), "back from full screen");
}

#[test]
fn a_window_with_no_place_yet_takes_the_one_it_has() {
    assert_eq!(kept(None, at(5, 6), false), Some(at(5, 6)));
    assert_eq!(kept(None, filling(true, false), false), Some(filling(true, false)));
    assert_eq!(kept(None, filling(true, true), false), Some(filling(false, true)));
}

#[test]
fn a_window_that_is_minimised_or_gone_changes_nothing() {
    let before = Some(WindowPlace { maximised: true, ..at(100, 100) });
    assert_eq!(kept(before, at(-32000, -32000), true), before);
    for (width, height) in [(0, 600), (800, 0)] {
        assert_eq!(kept(before, WindowPlace { width, height, ..at(0, 0) }, false), before);
    }
    assert_eq!(kept(None, at(0, 0), true), None);
}

/// The file an earlier version wrote: a place it cannot read would cost the person every setting.
#[test]
fn a_place_written_before_is_read() {
    let place: WindowPlace = serde_json::from_str(r#"{"x":1,"y":2,"width":800,"height":600}"#).unwrap();
    assert_eq!(place, at(1, 2));
}
