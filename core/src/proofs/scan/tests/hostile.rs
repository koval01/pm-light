//! Pictures made to keep the reader busy. Run by `scripts/attacks.sh` in a container.

use super::*;
use std::time::{Duration, Instant};

/// On the container's two cores the fuzzer's canvas took 3.1 s before pictures were made smaller, and the largest
/// sheet ran out of memory. Made smaller to 16 million pixels they took 1.2 s and 1.7 s.
const LONGEST_READ: Duration = Duration::from_millis(2500);

fn timed(name: &str, bytes: &[u8]) -> Duration {
    let start = Instant::now();
    let _ = read_sheets(bytes);
    let took = start.elapsed();
    println!("scan: {name} took {} ms", took.as_millis());
    took
}

/// A blank picture as large as the decoder lets through, written as a PNG.
fn blank_png(width: u32, height: u32) -> Vec<u8> {
    let mut png = Cursor::new(Vec::new());
    DynamicImage::ImageLuma8(GrayImage::from_pixel(width, height, Luma([255])))
        .write_to(&mut png, ImageFormat::Png)
        .unwrap();
    png.into_inner()
}

#[test]
#[ignore = "hostile input: run by scripts/attacks.sh in a container"]
fn a_vast_blank_canvas_is_read_in_bounded_time() {
    // Thirty bytes that the fuzzer found: a GIF whose canvas is 11,334 by 4,097 pixels around one of nothing.
    let gif = STANDARD.decode("R0lGODdhRiwBEAAAACxrACwAAQAAANgw///EOwoIAQ==").unwrap();
    assert!(timed("the fuzzer's canvas", &gif) < LONGEST_READ);
    // Three more of the kind. The fuzzer, built with its sanitizer, timed out on the first two at 16 and 9 million
    // pixels.
    for (name, base64) in [
        ("the second canvas", "R0lGODdhRiwBEAAAaywsAQAAMv8AANj////EOzsIAQ=="),
        ("the third canvas", "R0lGODdhRiwBEAAALCxiodxJhQMAANj/AL0A+f8HAQ5hRiwBEKEAAQEAAAAAAAAAvQ=="),
        // 10005 by 9984 pixels in 39 bytes, which the fuzzer timed out on although it read the picture at a million.
        ("the fourth canvas", "R0lGODdhFScAJwD/ISwDAAAAAAAAAPkDAOAARi/+////uLgC/zL/"),
    ] {
        assert!(timed(name, &STANDARD.decode(base64).unwrap()) < LONGEST_READ);
    }
    let largest = MOST_PIXELS_ACROSS - 1;
    assert!(timed("the largest blank sheet", &blank_png(largest, largest)) < LONGEST_READ);
}
