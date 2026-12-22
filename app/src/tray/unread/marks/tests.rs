use super::*;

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

#[test]
fn one_digit_sits_in_a_round_badge_at_the_top_right() {
    let mut picture = plain(128);
    count(&mut picture, "1");
    // Cells of 8: the badge is 56 by 56 at x 72, the one's stem the middle column, 24 to 32 from the left of it.
    assert_eq!(*picture.get_pixel(100, 28), WHITE, "the one's stem");
    assert_eq!(*picture.get_pixel(76, 28), RED, "the badge beside the digit");
    assert_eq!(*picture.get_pixel(100, 3), RED, "the badge above the digit");
    assert_eq!(*picture.get_pixel(72, 0), PLAIN, "outside the round corner");
    assert_eq!(*picture.get_pixel(60, 28), PLAIN, "left of the badge");
    assert_eq!(*picture.get_pixel(100, 60), PLAIN, "below the badge");
    assert_eq!(count_of(&picture, WHITE), 8 * 64, "eight cells of the one");
}

#[test]
fn three_glyphs_fill_the_pill_and_stay_inside_the_picture() {
    let mut picture = plain(128);
    count(&mut picture, "99+");
    // Two nines of twelve cells and a plus of five, each cell 8 by 8.
    assert_eq!(count_of(&picture, WHITE), (12 + 12 + 5) * 64);
    assert_eq!(*picture.get_pixel(127, 28), RED, "the pill reaches the right edge");
    assert_eq!(*picture.get_pixel(20, 28), RED, "and starts at 16 from the left");
    assert_eq!(*picture.get_pixel(12, 28), PLAIN);
    for y in 57..128 {
        for x in 0..128 {
            assert_eq!(*picture.get_pixel(x, y), PLAIN, "({x}, {y}) is below the pill");
        }
    }
}

#[test]
fn nothing_is_drawn_where_it_cannot_fit_or_mean_anything() {
    for (side, text) in [(8, "5"), (128, ""), (15, "1")] {
        let mut picture = plain(side);
        count(&mut picture, text);
        assert_eq!(picture, plain(side), "{side} {text:?}");
    }
    let mut wide = RgbaImage::from_pixel(128, 40, PLAIN);
    count(&mut wide, "1");
    assert_eq!(wide, RgbaImage::from_pixel(128, 40, PLAIN), "a picture too low for the pill");
}

#[test]
fn a_text_longer_than_the_picture_is_cut_at_its_edge_not_a_panic() {
    let mut picture = plain(32);
    count(&mut picture, "12345678901234567890");
    assert!(count_of(&picture, WHITE) > 0);
    assert_eq!(glyph('x'), [0; 5], "what is not a digit or a plus draws nothing");
}
