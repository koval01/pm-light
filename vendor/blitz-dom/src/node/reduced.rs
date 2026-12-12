//! PATCHED: pictures drawn smaller than they are. The renderer takes a few points of a picture for each pixel, so one
//! drawn at a sixth of its size lost five lines of every six: thin lines broke and small signs came out ragged. Here
//! such a picture is first made the size it is drawn at, every point of it counted, and kept for the next paint.

use image::{RgbaImage, imageops::FilterType};
use std::sync::{Arc, Mutex};

use super::RasterImageData;

/// The sizes kept of one picture. A mail may draw one picture at many.
const KEPT: usize = 4;

/// What has been made of a picture so far. It is no part of the picture: two are alike whatever was made of them.
#[derive(Debug, Clone, Default)]
pub struct Reduced(Arc<Mutex<Vec<RasterImageData>>>);

impl PartialEq for Reduced {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// Colour counts by how much of it shows: a clear point has a colour too, and would leave a dark rim.
fn weigh(picture: &mut RgbaImage) {
    for pixel in picture.pixels_mut() {
        let alpha = u16::from(pixel[3]);
        for part in &mut pixel.0[..3] {
            *part = ((u16::from(*part) * alpha + 127) / 255) as u8;
        }
    }
}

fn unweigh(picture: &mut RgbaImage) {
    for pixel in picture.pixels_mut() {
        let alpha = u16::from(pixel[3]);
        for part in &mut pixel.0[..3] {
            *part = if alpha == 0 { 0 } else { ((u16::from(*part) * 255 + alpha / 2) / alpha).min(255) as u8 };
        }
    }
}

/// The mean of every `across` by `down` points, for a picture many times too large: the finer filter would need
/// sixteen bytes for each of its points.
fn means(picture: &RgbaImage, across: u32, down: u32) -> RgbaImage {
    let (width, height) = (picture.width().div_ceil(across), picture.height().div_ceil(down));
    RgbaImage::from_fn(width, height, |x, y| {
        let (left, top) = (x * across, y * down);
        let (right, bottom) = ((left + across).min(picture.width()), (top + down).min(picture.height()));
        let mut sums = [0u32; 4];
        for sy in top..bottom {
            for sx in left..right {
                for (sum, part) in sums.iter_mut().zip(picture.get_pixel(sx, sy).0) {
                    *sum = sum.saturating_add(u32::from(part));
                }
            }
        }
        let count = ((right - left) * (bottom - top)).max(1);
        image::Rgba(sums.map(|sum| ((sum + count / 2) / count) as u8))
    })
}

impl RasterImageData {
    /// The picture for a place of `width` by `height` pixels: itself where it is not larger.
    pub fn at_size(&self, width: u32, height: u32) -> Self {
        let (width, height) = (width.clamp(1, self.width.max(1)), height.clamp(1, self.height.max(1)));
        if (width, height) == (self.width, self.height) {
            return self.clone();
        }
        let Ok(mut kept) = self.reduced.0.lock() else { return self.clone() };
        if let Some(found) = kept.iter().find(|one| (one.width, one.height) == (width, height)) {
            return found.clone();
        }
        let Some(mut picture) = RgbaImage::from_raw(self.width, self.height, self.data.data().to_vec()) else {
            return self.clone();
        };
        weigh(&mut picture);
        let (across, down) = (self.width / width / 2, self.height / height / 2);
        if across > 1 || down > 1 {
            picture = means(&picture, across.max(1), down.max(1));
        }
        let mut small = image::imageops::resize(&picture, width, height, FilterType::CatmullRom);
        unweigh(&mut small);
        let small = Self::new(width, height, Arc::new(small.into_raw()));
        if kept.len() >= KEPT {
            kept.remove(0);
        }
        kept.push(small.clone());
        small
    }
}
