//! PATCHED: pictures are held as they came, and their points are made when they are drawn, at the size they are drawn at.
//!
//! The renderer takes a few points of a picture for each pixel, so one drawn at a sixth of its size lost five lines of
//! every six: thin lines broke and small signs came out ragged. Such a picture is first made the size it is drawn at,
//! every point of it counted. And a mail of twelve photographs, three megabytes of files, held 75 MB of points, most of
//! them of pictures out of sight: what the last paint did not draw is let go (`BaseDocument::let_go_of_undrawn`).

use blitz_traits::net::Bytes;
use image::{ImageReader, RgbaImage, imageops::FilterType};
use linebender_resource_handle::Blob;
use std::io::Cursor;
use std::sync::{Arc, Mutex};

use super::RasterImageData;

/// The sizes made of one picture for one paint. A mail may draw one picture at many, and each size takes the whole
/// picture out of its file again: one of 4000 by 4000 points at 200 sizes took 24 seconds.
const KEPT: usize = 4;

/// The points of a picture at one size, in RGBA8.
#[derive(Debug, Clone)]
pub struct Points {
    pub width: u32,
    pub height: u32,
    pub data: Blob<u8>,
}

#[derive(Debug)]
struct Made {
    points: Points,
    /// Drawn since the last time what was not drawn was let go.
    drawn: bool,
}

/// A picture's file, and what has been made of it so far. The second is no part of the picture: two are alike whatever
/// was made of them.
#[derive(Debug, Clone)]
pub struct Held {
    file: Bytes,
    made: Arc<Mutex<Vec<Made>>>,
}

impl PartialEq for Held {
    fn eq(&self, other: &Self) -> bool {
        self.file == other.file
    }
}

fn reader(file: &[u8]) -> Option<ImageReader<Cursor<&[u8]>>> {
    ImageReader::new(Cursor::new(file)).with_guessed_format().ok()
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
    /// The picture in `file`, of which only the size is read. Nothing for what is no picture.
    pub fn from_file(file: Bytes) -> Result<Self, String> {
        let (width, height) = ImageReader::new(Cursor::new(&file))
            .with_guessed_format()
            .map_err(|error| error.to_string())?
            .into_dimensions()
            .map_err(|error| error.to_string())?;
        Ok(Self { width, height, held: Held { file, made: Arc::default() } })
    }

    /// Every point of the picture, made anew. Nothing for a file that is broken past its start.
    fn whole(&self) -> Option<RgbaImage> {
        let picture = reader(&self.held.file)?.decode().ok()?.into_rgba8();
        ((picture.width(), picture.height()) == (self.width, self.height)).then_some(picture)
    }

    /// The picture for a place of `width` by `height` pixels: its own size where the place is larger.
    pub fn at_size(&self, width: u32, height: u32) -> Option<Points> {
        let (width, height) = (width.clamp(1, self.width.max(1)), height.clamp(1, self.height.max(1)));
        let mut made = self.held.made.lock().ok()?;
        if let Some(found) = made.iter_mut().find(|one| (one.points.width, one.points.height) == (width, height)) {
            found.drawn = true;
            return Some(found.points.clone());
        }
        if made.len() >= KEPT {
            let Some(old) = made.iter().position(|one| !one.drawn) else { return nearest(&made, width) };
            made.remove(old);
        }
        let picture = self.whole()?;
        let picture = if (width, height) == (self.width, self.height) { picture } else { smaller(picture, width, height) };
        let points = Points { width, height, data: Blob::new(Arc::new(picture.into_raw())) };
        made.push(Made { points: points.clone(), drawn: true });
        Some(points)
    }

    /// Lets go of the sizes not drawn since this was last called.
    pub(crate) fn let_go_of_undrawn(&self) {
        if let Ok(mut made) = self.held.made.lock() {
            made.retain_mut(|one| std::mem::take(&mut one.drawn));
            made.shrink_to_fit();
        }
    }

    /// The bytes of points held now.
    pub(crate) fn bytes_held(&self) -> usize {
        self.held.made.lock().map_or(0, |made| made.iter().map(|one| one.points.data.len()).sum())
    }
}

/// Of the sizes there are, the smallest that is no smaller than `width`, or else the largest: the renderer does the rest.
fn nearest(made: &[Made], width: u32) -> Option<Points> {
    let sizes = || made.iter().map(|one| &one.points);
    let enough = sizes().filter(|points| points.width >= width).min_by_key(|points| points.width);
    enough.or_else(|| sizes().max_by_key(|points| points.width)).cloned()
}

/// The picture at a smaller size, every point of it counted.
fn smaller(mut picture: RgbaImage, width: u32, height: u32) -> RgbaImage {
    weigh(&mut picture);
    let (across, down) = (picture.width() / width / 2, picture.height() / height / 2);
    if across > 1 || down > 1 {
        picture = means(&picture, across.max(1), down.max(1));
    }
    let mut small = image::imageops::resize(&picture, width, height, FilterType::CatmullRom);
    unweigh(&mut small);
    small
}
