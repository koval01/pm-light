//! Pictures at the sizes the readers of codes can take: none without a pixel, and none too large to be read in time.

use image::{
    DynamicImage, GrayImage,
    imageops::{self, FilterType},
};

/// Codes are read from no more pixels than an A4 sheet at 300 dpi has, the scan the printed codes are made for
/// (`print.rs`). A larger picture is made smaller first, so that neither the time a scan takes nor its memory grows with
/// what the file claims to be: a GIF of thirty bytes that opened as 46 million pixels kept the readers busy for
/// seconds, and one of the largest size let through ran out of a gigabyte. Such a file now takes 0.7 s in a release
/// build (`scan::tests::hostile`, which holds it under 2.5 s).
///
/// The fuzzer's build, with its sanitizer and coverage, spent over ten seconds on those same 9 million pixels, about
/// fifteen times as long, and reported each as a hang. It reads a smaller picture, so that it keeps looking for crashes
/// in every step instead; the time at the real size is held by the test above, in a release build.
pub(super) const MOST_PIXELS_READ: u64 = if cfg!(feature = "fuzzing") { 1_000_000 } else { 9_000_000 };

/// A picture no row or no column wide holds no code, and the readers and `image` itself fail on one: a GIF 0 pixels
/// wide and 11379 high ended the check with a panic (found by the fuzzer).
pub(super) fn has_area(image: &DynamicImage) -> bool {
    image.width() > 0 && image.height() > 0
}

/// The picture at a size the readers finish in good time: as it is, or made smaller to `MOST_PIXELS_READ` with its
/// shape kept. It is averaged down without a copy at full size, which a filtered resize would make.
pub(super) fn within_reach(image: DynamicImage) -> DynamicImage {
    let (width, height) = (u64::from(image.width()), u64::from(image.height()));
    if width * height <= MOST_PIXELS_READ {
        return image;
    }
    let narrower = (MOST_PIXELS_READ * width / height).isqrt().clamp(1, width);
    let shorter = (narrower * height / width).max(1);
    let (Ok(narrower), Ok(shorter)) = (u32::try_from(narrower), u32::try_from(shorter)) else {
        return DynamicImage::new_luma8(1, 1);
    };
    image.thumbnail_exact(narrower, shorter)
}

/// The picture at this many percent of its size, and never less than a pixel either way: one a pixel wide came out with
/// no width at all, and reading it ended the check with a panic inside `image` (found by the fuzzer).
pub(super) fn made_smaller(full: &GrayImage, percent: u32) -> GrayImage {
    if percent == 100 {
        return full.clone();
    }
    let side = |of: u32| (of * percent / 100).max(1);
    imageops::resize(full, side(full.width()), side(full.height()), FilterType::Triangle)
}
