use super::*;

const WHITE: Rgba<u8> = Rgba([255, 255, 255, 255]);
const PLAIN: Rgba<u8> = Rgba([10, 20, 30, 255]);

fn plain(side: u32) -> RgbaImage {
    RgbaImage::from_pixel(side, side, PLAIN)
}

fn count_of(picture: &RgbaImage, colour: Rgba<u8>) -> usize {
    picture.pixels().filter(|pixel| **pixel == colour).count()
}

#[test]
fn the_taskbar_shows_up_to_99_and_then_99_plus() {
    assert_eq!(on_icon(0), None);
    assert_eq!(on_icon(1).as_deref(), Some("1"));
    assert_eq!(on_icon(99).as_deref(), Some("99"));
    assert_eq!(on_icon(100).as_deref(), Some("99+"));
    assert_eq!(on_icon(u64::MAX).as_deref(), Some("99+"));
}

#[test]
fn a_dot_sits_in_the_top_right_corner_and_nowhere_else() {
    let mut picture = plain(32);
    dot(&mut picture);
    // The radius is 9: its centre at (23, 9).
    assert_eq!(*picture.get_pixel(23, 9), RED);
    assert_eq!(*picture.get_pixel(31, 9), RED);
    assert_eq!(*picture.get_pixel(23, 0), RED);
    assert_eq!(*picture.get_pixel(31, 0), PLAIN, "the corner is outside the round");
    assert_eq!(*picture.get_pixel(13, 9), PLAIN);
    assert_eq!(*picture.get_pixel(23, 19), PLAIN);
    assert_eq!(*picture.get_pixel(0, 31), PLAIN);
    let red = count_of(&picture, RED);
    assert!((230..=280).contains(&red), "{red} pixels: a circle of radius 9 has about 254");
}

/// The left, top, right and bottom edge of the pixels of this colour.
fn edges(picture: &RgbaImage, colour: Rgba<u8>) -> (u32, u32, u32, u32) {
    let found = || picture.enumerate_pixels().filter(|(_, _, pixel)| **pixel == colour);
    let (left, right) = (found().map(|(x, ..)| x).min(), found().map(|(x, ..)| x).max());
    let (top, bottom) = (found().map(|(_, y, _)| y).min(), found().map(|(_, y, _)| y).max());
    (left.unwrap(), top.unwrap(), right.unwrap(), bottom.unwrap())
}

fn marked(text: &str) -> RgbaImage {
    let mut picture = plain(128);
    count(&mut picture, text);
    picture
}

#[test]
fn one_digit_sits_in_a_round_badge_at_the_top_right() {
    let picture = marked("7");
    assert_eq!(edges(&picture, RED), (80, 0, 127, 47), "forty-eight across, in the corner");
    assert_eq!(*picture.get_pixel(127, 0), PLAIN, "the corner is outside the round");
    assert_eq!(*picture.get_pixel(78, 24), PLAIN, "left of the badge");
    assert_eq!(*picture.get_pixel(100, 49), PLAIN, "below the badge");
}

#[test]
fn a_seven_is_a_seven() {
    let picture = marked("7");
    let (left, top, right, bottom) = edges(&picture, WHITE);
    assert_eq!(*picture.get_pixel(left + 1, top + 1), WHITE, "its bar starts at the left");
    assert_eq!(*picture.get_pixel(right - 1, top + 1), WHITE, "and ends at the right");
    assert_eq!(*picture.get_pixel(left + 4, bottom - 1), WHITE, "its foot is on the left");
    assert_eq!(*picture.get_pixel(right - 1, bottom - 1), RED, "and nothing is under its bar's end");
}

#[test]
fn each_count_is_in_the_middle_of_its_pill() {
    for text in (1..=99).map(|count| count.to_string()).chain(["99+".to_string()]) {
        let picture = marked(&text);
        let (pill, written) = (edges(&picture, RED), edges(&picture, WHITE));
        let beside = (written.0 - pill.0).abs_diff(pill.2 - written.2);
        let above = (written.1 - pill.1).abs_diff(pill.3 - written.3);
        assert!(beside <= 4 && above <= 2, "{text}: {beside} off sideways, {above} up or down");
        assert!(written.0 >= pill.0 + 5 && written.2 + 5 <= pill.2, "{text} is too close to the pill's ends");
    }
}

#[test]
fn each_character_is_drawn_and_like_no_other() {
    let drawn: Vec<_> = "0123456789+".chars().map(|character| marked(&character.to_string())).collect();
    for (at, picture) in drawn.iter().enumerate() {
        assert!(count_of(picture, WHITE) > 50, "{at} is hardly there");
        assert!(drawn.iter().skip(at + 1).all(|other| other != picture), "{at} looks like another");
    }
}

#[test]
fn the_longest_count_leaves_the_envelope_in_sight() {
    let picture = marked("99+");
    let (left, _, right, bottom) = edges(&picture, RED);
    assert!(left >= 40, "the pill starts at {left}");
    assert_eq!((right, bottom), (127, 47));
}

#[test]
fn what_is_no_count_draws_nothing() {
    for text in ["", "x", "1x", "-1"] {
        assert_eq!(marked(text), plain(128), "{text:?}");
    }
}

#[test]
fn a_text_longer_than_the_picture_is_cut_at_its_edge_not_a_panic() {
    let mut picture = plain(32);
    count(&mut picture, "12345678901234567890");
    assert!(count_of(&picture, RED) > 0);
}
