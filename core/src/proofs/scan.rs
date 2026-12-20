//! Reads check codes from a scan or a photo. The file is hostile until proven otherwise: its size is
//! limited before it is decoded, and this runs on a worker, where a panic costs one scan.

use crate::error::{Error, Result};
use base64::{Engine, engine::general_purpose::STANDARD};
use flate2::read::ZlibDecoder;
use image::{
    DynamicImage, GrayImage, ImageFormat, ImageReader, Limits, RgbImage,
    imageops::{self, FilterType},
};
use rxing::{BarcodeFormat, DecodeHints};
use std::{
    collections::HashSet,
    io::{Cursor, Read},
};

/// A sheet at 600 dpi fits, with room to spare.
#[cfg(not(feature = "fuzzing"))]
const MOST_PIXELS_ACROSS: u32 = 12_000;
/// The fuzzer's build takes 13 s to make a picture of 100 million pixels smaller, which a GIF of 39 bytes asked for, and
/// reported that as a hang. It refuses such a size sooner, and still has to make the largest it takes smaller.
#[cfg(feature = "fuzzing")]
const MOST_PIXELS_ACROSS: u32 = 3_000;
const MOST_MEMORY: u64 = 512 * 1024 * 1024;
/// Codes are read from no more pixels than an A4 sheet at 300 dpi has, the scan the printed codes are made for
/// (`print.rs`). A larger picture is made smaller first, so that neither the time a scan takes nor its memory grows with
/// what the file claims to be: a GIF of thirty bytes that opened as 46 million pixels kept the readers busy for
/// seconds, and one of the largest size let through ran out of a gigabyte. Such a file now takes 0.7 s in a release
/// build (`scan::tests::hostile`, which holds it under 2.5 s).
#[cfg(not(feature = "fuzzing"))]
const MOST_PIXELS_READ: u64 = 9_000_000;
/// The fuzzer's build, with its sanitizer and coverage, spent over ten seconds on those same 9 million pixels, about
/// fifteen times as long, and reported each as a hang. It reads a smaller picture, so that it keeps looking for crashes
/// in every step instead; the time at the real size is held by the test above, in a release build.
#[cfg(feature = "fuzzing")]
const MOST_PIXELS_READ: u64 = 1_000_000;
const PREVIEW_WIDTH: u32 = 1100;
const MAX_CODE_BYTES: usize = 4096;
const SCALES: [u32; 5] = [100, 66, 50, 40, 33];
const PARTS: [u32; 2] = [2, 3];
/// Looking at every fourth pixel finds blocks as well as looking at all of them.
const SAMPLE: u32 = 4;
const INK: u8 = 128;
/// In parts of the sheet's width: white this wide parts two blocks, and a block is no narrower
/// than the other. About 2 mm and 18 mm on A4.
const GAP_PARTS: u32 = 100;
const LEAST_BLOCK_PARTS: u32 = 12;
const MOST_PDF_PAGES: usize = 64;
const PDF_DICTIONARY_BYTES: usize = 4096;

fn decoded(bytes: &[u8]) -> Result<DynamicImage> {
    let mut reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format().map_err(Error::other_from)?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(MOST_PIXELS_ACROSS);
    limits.max_image_height = Some(MOST_PIXELS_ACROSS);
    limits.max_alloc = Some(MOST_MEMORY);
    reader.limits(limits);
    reader.decode().map_err(|_| Error::UnreadableScan)
}

fn codes_at(image: GrayImage) -> Vec<String> {
    let mut prepared = rqrr::PreparedImage::prepare(image);
    prepared
        .detect_grids()
        .iter()
        .filter_map(|grid| {
            let mut bytes = Vec::new();
            grid.decode_to(&mut bytes).ok()?;
            (bytes.len() <= MAX_CODE_BYTES).then(|| String::from_utf8(bytes).ok())?
        })
        .collect()
}

fn keep(found: &mut Vec<String>, codes: Vec<String>) {
    for code in codes {
        if code.len() <= MAX_CODE_BYTES && !found.contains(&code) {
            found.push(code);
        }
    }
}

/// Finds codes `codes_at` misses on worn sheets, and is the stronger of the two on stains and fading.
fn codes_by_pattern(picture: &GrayImage, hints: &mut DecodeHints) -> Vec<String> {
    let (width, height) = picture.dimensions();
    rxing::helpers::detect_multiple_in_luma_with_hints(picture.as_raw().clone(), width, height, hints)
        .map_or_default(|found| found.iter().map(|code| code.getText().to_string()).collect())
}

#[derive(Clone, Copy)]
struct Area {
    x: u32,
    y: u32,
    width: u32,
    height: u32,
}

/// Stretches along one direction that hold ink, ignoring gaps too narrow to part two things.
fn ink_runs(profile: &[u32], gap: usize) -> Vec<(usize, usize)> {
    let mut runs: Vec<(usize, usize)> = Vec::new();
    for (at, ink) in profile.iter().enumerate() {
        if *ink == 0 {
            continue;
        }
        match runs.last_mut() {
            Some((_, end)) if at - *end <= gap => *end = at,
            _ => runs.push((at, at)),
        }
    }
    runs
}

fn split(full: &GrayImage, area: Area, across: bool, gap: u32) -> Vec<Area> {
    let (length, other) = if across { (area.width, area.height) } else { (area.height, area.width) };
    let mut profile = vec![0; (length / SAMPLE) as usize + 1];
    for along in (0..length).step_by(SAMPLE as usize) {
        let mut ink = 0;
        for side in (0..other).step_by(SAMPLE as usize) {
            let (x, y) = if across { (along, side) } else { (side, along) };
            if full.get_pixel_checked(area.x + x, area.y + y).is_some_and(|pixel| pixel.0[0] < INK) {
                ink += 1;
            }
        }
        // A speck of dust on the scanner is not a thing on the sheet.
        if let Some(slot) = profile.get_mut((along / SAMPLE) as usize) {
            *slot = if ink > 2 { ink } else { 0 };
        }
    }
    ink_runs(&profile, (gap / SAMPLE) as usize)
        .into_iter()
        .filter_map(|(start, end)| {
            let (start, end) = (u32::try_from(start).ok()? * SAMPLE, u32::try_from(end).ok()? * SAMPLE + SAMPLE);
            let size = end.min(length).checked_sub(start)?;
            Some(if across {
                Area { x: area.x + start, width: size, ..area }
            } else {
                Area { y: area.y + start, height: size, ..area }
            })
        })
        .collect()
}

/// The square blocks on a sheet, cut apart along the white between them: a code alone in a picture
/// is read where one among its neighbours is not, and no layout has to be known for this.
fn blocks(full: &GrayImage) -> Vec<Area> {
    let gap = full.width() / GAP_PARTS;
    let least = full.width() / LEAST_BLOCK_PARTS;
    let mut areas = vec![Area { x: 0, y: 0, width: full.width(), height: full.height() }];
    for across in [false, true, false, true] {
        areas = areas.into_iter().flat_map(|area| split(full, area, across, gap)).collect();
    }
    areas.retain(|area| {
        let (short, long) = (area.width.min(area.height), area.width.max(area.height));
        short >= least && long <= short * 2
    });
    areas
}

/// Each reader has sizes it misses and damage it survives, so a sheet is read by both, whole at
/// several sizes, then in overlapping parts: one code alone in a picture is easier to lock on to.
fn codes_in(image: &DynamicImage) -> Vec<String> {
    let full = image.to_luma8();
    let mut hints = DecodeHints {
        TryHarder: Some(true),
        PossibleFormats: Some(HashSet::from([BarcodeFormat::QR_CODE])),
        ..DecodeHints::default()
    };
    let mut found = Vec::new();
    for percent in SCALES {
        let (width, height) = (full.width() * percent / 100, full.height() * percent / 100);
        let scaled =
            if percent == 100 { full.clone() } else { imageops::resize(&full, width, height, FilterType::Triangle) };
        keep(&mut found, codes_by_pattern(&scaled, &mut hints));
        keep(&mut found, codes_at(scaled));
    }
    for area in blocks(&full) {
        let margin = full.width() / GAP_PARTS;
        let (x, y) = (area.x.saturating_sub(margin), area.y.saturating_sub(margin));
        let block = imageops::crop_imm(&full, x, y, area.width + margin * 2, area.height + margin * 2).to_image();
        keep(&mut found, codes_by_pattern(&block, &mut hints));
        keep(&mut found, codes_at(block));
    }
    let (width, height) = full.dimensions();
    for parts in PARTS {
        let (part_width, part_height) = (width / parts, height / parts);
        for row in 0..parts * 2 - 1 {
            for column in 0..parts * 2 - 1 {
                let (x, y) = (column * part_width / 2, row * part_height / 2);
                let part = imageops::crop_imm(&full, x, y, part_width, part_height).to_image();
                keep(&mut found, codes_by_pattern(&part, &mut hints));
            }
        }
    }
    found
}

/// The picture at a size the readers finish in good time: as it is, or made smaller to `MOST_PIXELS_READ` with its
/// shape kept. It is averaged down without a copy at full size, which a filtered resize would make.
fn within_reach(image: DynamicImage) -> DynamicImage {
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

fn preview(image: &DynamicImage) -> Option<String> {
    let small = image.resize(PREVIEW_WIDTH, PREVIEW_WIDTH * 2, FilterType::Triangle).to_rgb8();
    let mut bytes = Cursor::new(Vec::new());
    small.write_to(&mut bytes, ImageFormat::Jpeg).ok()?;
    Some(format!("data:image/jpeg;base64,{}", STANDARD.encode(bytes.into_inner())))
}

fn find(bytes: &[u8], wanted: &[u8], from: usize) -> Option<usize> {
    let rest = bytes.get(from..)?;
    rest.windows(wanted.len()).position(|part| part == wanted).map(|at| at + from)
}

fn contains(bytes: &[u8], wanted: &[u8]) -> bool {
    find(bytes, wanted, 0).is_some()
}

/// The number after a name in a PDF dictionary.
fn number_after(dictionary: &[u8], name: &[u8]) -> Option<u32> {
    let after = dictionary.get(find(dictionary, name, 0)? + name.len()..)?;
    let digits: Vec<u8> =
        after.iter().copied().skip_while(u8::is_ascii_whitespace).take_while(u8::is_ascii_digit).collect();
    String::from_utf8(digits).ok()?.parse().ok()
}

/// Flate pictures are unpacked only as far as their size says they can reach.
fn flate_page(dictionary: &[u8], data: &[u8]) -> Option<DynamicImage> {
    let (width, height) = (number_after(dictionary, b"/Width")?, number_after(dictionary, b"/Height")?);
    if width > MOST_PIXELS_ACROSS || height > MOST_PIXELS_ACROSS {
        return None;
    }
    let colours: u32 = if contains(dictionary, b"/DeviceGray") { 1 } else { 3 };
    if number_after(dictionary, b"/BitsPerComponent") != Some(8) || contains(dictionary, b"/Predictor") {
        return None;
    }
    let size = u64::from(width) * u64::from(height) * u64::from(colours);
    if size > MOST_MEMORY {
        return None;
    }
    let mut pixels = Vec::new();
    ZlibDecoder::new(data).take(size).read_to_end(&mut pixels).ok()?;
    if colours == 1 {
        GrayImage::from_raw(width, height, pixels).map(DynamicImage::ImageLuma8)
    } else {
        RgbImage::from_raw(width, height, pixels).map(DynamicImage::ImageRgb8)
    }
}

/// The pictures in a scanned PDF. A scanner writes one picture for each page, so this reads those
/// and draws nothing: a PDF made of text and shapes has no pictures, and stays unreadable here.
/// Each is handed to `take` as soon as it is decoded, so that only one is ever held at its full size.
fn pdf_pages(bytes: &[u8], mut take: impl FnMut(DynamicImage)) -> usize {
    let (mut pages, mut at) = (0, 0);
    while pages < MOST_PDF_PAGES {
        let Some(mark) = find(bytes, b"stream", at) else { break };
        at = mark + 1;
        let start = mark.saturating_sub(PDF_DICTIONARY_BYTES);
        let Some(before) = bytes.get(start..mark) else { continue };
        let opened = before.windows(3).rposition(|part| part == b"obj").unwrap_or(0);
        let Some(dictionary) = before.get(opened..) else { continue };
        if !contains(dictionary, b"/Image") {
            continue;
        }
        let mut data_start = mark + b"stream".len();
        data_start += match bytes.get(data_start..data_start + 2) {
            Some(b"\r\n") => 2,
            _ => 1,
        };
        let Some(end) = find(bytes, b"endstream", data_start) else { break };
        // Past the whole word, or the next search finds `stream` inside it; and never back, so no file can loop this.
        at = (end + b"endstream".len()).max(at);
        let Some(data) = bytes.get(data_start..end) else { continue };
        let page = if contains(dictionary, b"/DCTDecode") {
            decoded(data).ok()
        } else if contains(dictionary, b"/FlateDecode") {
            flate_page(dictionary, data)
        } else {
            None
        };
        if let Some(page) = page.filter(has_area) {
            take(page);
            pages += 1;
        }
    }
    pages
}

/// A picture no row or no column wide holds no code, and the readers and `image` itself fail on one: a GIF 0 pixels
/// wide and 11379 high ended the check with a panic (found by the fuzzer).
fn has_area(image: &DynamicImage) -> bool {
    image.width() > 0 && image.height() > 0
}

/// The codes in a file, and a picture of each sheet to put beside what they say.
pub fn read_sheets(bytes: &[u8]) -> Result<(Vec<String>, Vec<String>)> {
    let (mut codes, mut pictures) = (Vec::new(), Vec::new());
    let mut read = |page: DynamicImage| {
        let page = within_reach(page);
        keep(&mut codes, codes_in(&page));
        pictures.extend(preview(&page));
    };
    if bytes.starts_with(b"%PDF") {
        if pdf_pages(bytes, &mut read) == 0 {
            return Err(Error::UnreadableScan);
        }
    } else {
        read(Some(decoded(bytes)?).filter(has_area).ok_or(Error::UnreadableScan)?);
    }
    Ok((codes, pictures))
}

#[cfg(test)]
mod tests;
