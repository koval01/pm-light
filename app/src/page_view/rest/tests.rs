use super::*;

fn band(top: u32, rows: u32) -> Band {
    Band { top, rows }
}

#[test]
fn only_what_is_in_sight_stays() {
    assert_eq!(in_sight(band(1000, 3000), 2000, 1000), Some(band(2000, 1000)));
    assert_eq!(in_sight(band(0, 3000), 0, 1000), Some(band(0, 1000)), "at the start of a mail");
    assert_eq!(in_sight(band(1000, 3000), 3500, 1000), Some(band(3500, 500)), "where the band ends first");
}

#[test]
fn a_band_with_nothing_to_spare_is_left_alone() {
    assert_eq!(in_sight(band(0, 400), 0, 1000), None, "a mail shorter than the pane");
    assert_eq!(in_sight(band(2000, 1000), 2000, 1000), None, "let go of once already");
    assert_eq!(in_sight(band(1000, 1000), 5000, 1000), None, "nothing of it is in sight");
    assert_eq!(in_sight(band(0, 0), 0, 1000), None);
}

#[test]
fn the_rows_kept_are_those_that_were_there() {
    let mut picture = SharedPixelBuffer::<Rgb8Pixel>::new(2, 6);
    for (at, pixel) in picture.make_mut_slice().iter_mut().enumerate() {
        pixel.r = u8::try_from(at / 2).unwrap();
    }
    let kept = cut(&picture, band(10, 6), band(12, 3)).unwrap();
    assert_eq!((kept.width(), kept.height()), (2, 3));
    assert_eq!(kept.as_slice().iter().map(|pixel| pixel.r).collect::<Vec<_>>(), [2, 2, 3, 3, 4, 4]);
    assert!(cut(&picture, band(10, 6), band(14, 3)).is_none(), "past the end of the picture");
    assert!(cut(&picture, band(10, 6), band(8, 2)).is_none(), "before its start");
}
