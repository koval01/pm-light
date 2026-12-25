use super::*;
use crate::mail_picture::{TALLEST, WIDTH};

fn tiny_png() -> Vec<u8> {
    let mut png = Vec::new();
    image::RgbaImage::from_pixel(2, 2, image::Rgba([1, 2, 3, 255]))
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap_or_default();
    png
}

#[test]
fn a_devtools_answer_gives_its_png() {
    use base64::Engine as _;
    let png = tiny_png();
    let answer = format!(r#"{{"data":"{}"}}"#, base64::engine::general_purpose::STANDARD.encode(&png));
    assert_eq!(png_of_devtools(&answer), Some(png));
}

#[test]
fn a_devtools_answer_without_a_png_gives_nothing() {
    use base64::Engine as _;
    let not_png = base64::engine::general_purpose::STANDARD.encode(b"<svg/>");
    for answer in ["", "{}", r#"{"data":5}"#, r#"{"data":"%%%"}"#, &format!(r#"{{"data":"{not_png}"}}"#), "[1,2]"] {
        assert_eq!(png_of_devtools(answer), None, "{answer}");
    }
}

#[test]
fn a_bitmap_for_windows_runs_from_the_bottom_row_in_blue_green_red() {
    let mut picture = image::RgbaImage::new(2, 2);
    picture.put_pixel(0, 0, image::Rgba([10, 20, 30, 255]));
    picture.put_pixel(1, 1, image::Rgba([40, 50, 60, 128]));
    let bitmap = dib(&picture);
    assert_eq!(bitmap.len(), 40 + 2 * 2 * 4);
    assert_eq!(bitmap.get(0..4), Some(&40_u32.to_le_bytes()[..]));
    assert_eq!(bitmap.get(4..8), Some(&2_i32.to_le_bytes()[..]));
    assert_eq!(bitmap.get(8..12), Some(&2_i32.to_le_bytes()[..]), "positive height: bottom up");
    assert_eq!(bitmap.get(12..14), Some(&1_u16.to_le_bytes()[..]));
    assert_eq!(bitmap.get(14..16), Some(&32_u16.to_le_bytes()[..]));
    assert!(bitmap.get(16..40).is_some_and(|rest| rest.iter().all(|byte| *byte == 0)));
    // The bottom row first: its second pixel is (40, 50, 60).
    assert_eq!(bitmap.get(40..48), Some(&[0, 0, 0, 0, 60, 50, 40, 0][..]));
    // Then the top row: its first pixel is (10, 20, 30).
    assert_eq!(bitmap.get(48..52), Some(&[30, 20, 10, 0][..]));
}

#[test]
fn cairo_pixels_come_out_straight_and_in_order() {
    // One row of two pixels and a padded stride: opaque red, and half-covered white (premultiplied to 128).
    let data = [0, 0, 255, 255, 128, 128, 128, 128, 9, 9, 9, 9];
    let picture = rgba_of_argb32(&data, 2, 1, 12).unwrap_or_default();
    assert_eq!(picture.get_pixel(0, 0).0, [255, 0, 0, 255]);
    assert_eq!(picture.get_pixel(1, 0).0, [255, 255, 255, 128]);
}

#[test]
fn cairo_pixels_that_do_not_fit_their_sizes_are_refused() {
    let data = [0_u8; 16];
    assert!(rgba_of_argb32(&data, 2, 2, 4).is_none(), "a stride shorter than a row");
    assert!(rgba_of_argb32(&data, 2, 3, 8).is_none(), "more rows than data");
    assert!(rgba_of_argb32(&data, -1, 2, 8).is_none());
    assert!(rgba_of_argb32(&data, 0, 2, 8).is_none());
    assert!(rgba_of_argb32(&data, 2, 2, -8).is_none());
    assert!(rgba_of_argb32(&[0, 0, 0, 0], 1, 1, 4).is_some_and(|picture| picture.get_pixel(0, 0).0 == [0, 0, 0, 0]));
}

#[test]
fn a_full_document_is_cut_where_the_picture_ends() {
    // Drawn twice as fine: 1440 pixels across a page of 720 points, 16000 points high at most.
    assert_eq!(kept_rows(100_000, 1440, WIDTH, TALLEST), 32_000);
    assert_eq!(kept_rows(500, 1440, WIDTH, TALLEST), 500, "a short one keeps every row");
    assert_eq!(kept_rows(500, 720, WIDTH, 100.0), 100);
}

#[test]
fn sizes_that_make_no_sense_keep_every_row() {
    for (wide, across, high) in
        [(0, WIDTH, 10.0), (1440, 0.0, 10.0), (1440, f64::NAN, 10.0), (1440, WIDTH, f64::INFINITY)]
    {
        assert_eq!(kept_rows(300, wide, across, high), 300);
    }
}
