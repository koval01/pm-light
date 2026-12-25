use super::*;
use image::{ImageFormat, Rgba, RgbaImage};
use std::io::Cursor;

fn png(width: u32, height: u32) -> Vec<u8> {
    let mut png = Vec::new();
    let picture = RgbaImage::from_pixel(width, height, Rgba([200, 10, 20, 255]));
    picture.write_to(&mut Cursor::new(&mut png), ImageFormat::Png).unwrap();
    png
}

#[test]
fn a_small_picture_has_its_own_size_in_points() {
    assert_eq!(fitted((100, 50), 1.0, (800, 600)), (100, 50));
    assert_eq!(fitted((100, 50), 2.0, (1600, 1200)), (200, 100), "as large on a display twice as fine");
}

#[test]
fn a_large_picture_fits_its_room_and_keeps_its_shape() {
    assert_eq!(fitted((4000, 3000), 1.0, (800, 580)), (773, 580));
    assert_eq!(fitted((4000, 1000), 2.0, (800, 580)), (800, 200));
}

#[test]
fn a_picture_as_thin_as_a_line_keeps_a_pixel() {
    assert_eq!(fitted((50_000_000, 1), 1.0, (800, 580)), (800, 1));
    assert_eq!(fitted((1, 1), 1.0, (0, 0)), (1, 1), "before the sheet has a size");
}

#[test]
fn a_picture_comes_shrunk_to_its_pixels() {
    let pixels = made("image/png", &png(400, 200), 1.0, (100, 100)).unwrap();
    assert_eq!((pixels.width(), pixels.height()), (100, 50));
    let first = pixels.as_slice().first().unwrap();
    assert_eq!((first.r, first.g, first.b, first.a), (200, 10, 20, 255));
}

#[test]
fn what_does_not_decode_is_no_picture() {
    let mut broken = png(400, 200);
    broken.truncate(60);
    assert!(made("image/png", &broken, 1.0, (100, 100)).is_none());
    assert!(made("image/svg+xml", b"<svg/>", 1.0, (100, 100)).is_none(), "an SVG is the engine's");
}
