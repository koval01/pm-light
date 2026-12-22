//! What is drawn over the envelope when mail waits: a dot, or the count in a pill, in the top right corner, flat.

use image::{Rgba, RgbaImage};
use std::fmt::Write as _;

const RED: Rgba<u8> = Rgba([229, 72, 77, 255]);
/// What fits on the taskbar's icon. Anything longer means "a lot".
const MOST_ON_ICON: u64 = 99;

/// The pill's height and the size of its text, where the picture is this many points across. The digits are a little
/// over half the pill's height, as on a phone's or a Mac's icons.
const ACROSS: f32 = 128.0;
const TALL: f32 = 48.0;
const TEXT: f32 = 36.0;
/// What the pill leaves beside its text, both sides together.
const BESIDE: f32 = 16.0;
/// How high Inter's digits are, of the font's size.
const DIGIT_HEIGHT: f32 = 0.728;

/// The count as the taskbar's icon shows it.
pub fn on_icon(count: u64) -> Option<String> {
    match count {
        0 => None,
        1..=MOST_ON_ICON => Some(count.to_string()),
        _ => Some(format!("{MOST_ON_ICON}+")),
    }
}

/// A dot three tenths of the icon wide in its top right corner.
pub fn dot(picture: &mut RgbaImage) {
    let (width, _) = picture.dimensions();
    let radius = i64::from(width * 3 / 10);
    let (centre_x, centre_y) = (2 * (i64::from(width) - radius), 2 * radius);
    for (x, y, pixel) in picture.enumerate_pixels_mut() {
        let (dx, dy) = (2 * i64::from(x) + 1 - centre_x, 2 * i64::from(y) + 1 - centre_y);
        if dx * dx + dy * dy <= 4 * radius * radius {
            *pixel = RED;
        }
    }
}

/// `text`, digits and a plus, in white on a red pill in the top right corner of a square picture.
pub fn count(picture: &mut RgbaImage, text: &str) {
    if let Some(mark) = pill(text).and_then(|svg| crate::pictures::drawn(svg.as_bytes(), picture.width())) {
        image::imageops::overlay(picture, &mark, 0, 0);
    }
}

fn pill(text: &str) -> Option<String> {
    let scale = TEXT / 1000.0;
    let mut outlines = String::new();
    let mut written = 0_u16;
    for character in text.chars() {
        let (advance, outline) = digits::digit(character)?;
        let _ = write!(outlines, r#"<path transform="translate({written})" d="{outline}"/>"#);
        written = written.checked_add(advance)?;
    }
    if written == 0 {
        return None;
    }
    let long = f32::from(written) * scale;
    let wide = (long + BESIDE).max(TALL);
    let (left, x) = (ACROSS - wide, ACROSS - f32::midpoint(wide, long));
    let baseline = f32::midpoint(TALL, TEXT * DIGIT_HEIGHT);
    let [red, green, blue, _] = RED.0;
    let round = TALL / 2.0;
    Some(format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {ACROSS} {ACROSS}"><rect x="{left}" width="{wide}" height="{TALL}" rx="{round}" fill="rgb({red},{green},{blue})"/><g fill="white" transform="translate({x} {baseline}) scale({scale})">{outlines}</g></svg>"#
    ))
}

mod digits;

#[cfg(test)]
mod tests;
