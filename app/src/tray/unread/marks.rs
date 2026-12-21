//! What is drawn over the envelope when mail waits: a dot, or the count in a pill, in the top right corner, flat.
//!
//! The digits are our own, three cells by five, rather than a font and a crate to draw it: eleven shapes for a number
//! a system shrinks to a few pixels, which a font's curves would only blur. Nothing outside the app reaches them.

use image::{Rgba, RgbaImage};

const RED: Rgba<u8> = Rgba([229, 72, 77, 255]);
const WHITE: Rgba<u8> = Rgba([255, 255, 255, 255]);
/// What fits on the taskbar's icon. Anything longer means "a lot".
const MOST_ON_ICON: u64 = 99;

/// Each row of a glyph, its three cells from the left in the three low bits.
const fn glyph(character: char) -> [u8; 5] {
    match character {
        '0' => [0b111, 0b101, 0b101, 0b101, 0b111],
        '1' => [0b010, 0b110, 0b010, 0b010, 0b111],
        '2' => [0b111, 0b001, 0b111, 0b100, 0b111],
        '3' => [0b111, 0b001, 0b111, 0b001, 0b111],
        '4' => [0b101, 0b101, 0b111, 0b001, 0b001],
        '5' => [0b111, 0b100, 0b111, 0b001, 0b111],
        '6' => [0b111, 0b100, 0b111, 0b101, 0b111],
        '7' => [0b111, 0b001, 0b001, 0b001, 0b001],
        '8' => [0b111, 0b101, 0b111, 0b101, 0b111],
        '9' => [0b111, 0b101, 0b111, 0b001, 0b111],
        '+' => [0b000, 0b010, 0b111, 0b010, 0b000],
        _ => [0; 5],
    }
}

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

/// `text` in white on a red pill in the top right corner. The picture is sixteen cells across; a glyph takes three,
/// with one between two glyphs, and the pill is seven high. Three glyphs fill fourteen.
pub fn count(picture: &mut RgbaImage, text: &str) {
    let (width, height) = picture.dimensions();
    let cell = width / 16;
    let glyphs = u32::try_from(text.chars().count()).unwrap_or(u32::MAX);
    if cell == 0 || glyphs == 0 || 7 * cell > height {
        return;
    }
    let tall = 7 * cell;
    let written = glyphs.saturating_mul(4 * cell) - cell;
    let wide = (written + 3 * cell).clamp(tall, width);
    let left = width - wide;
    pill(picture, left, wide, tall);
    let mut x = left + (wide.saturating_sub(written)) / 2;
    for character in text.chars() {
        for (row, bits) in (0..).zip(glyph(character)) {
            for column in 0..3 {
                if bits & (0b100 >> column) != 0 {
                    fill(picture, x + column * cell, cell + row * cell, cell);
                }
            }
        }
        x = x.saturating_add(4 * cell);
    }
}

/// A bar with round ends, `tall` high, from `left` to the right edge, at the top.
fn pill(picture: &mut RgbaImage, left: u32, wide: u32, tall: u32) {
    let (start, end, middle) =
        (2 * i64::from(left) + i64::from(tall), 2 * i64::from(left + wide) - i64::from(tall), i64::from(tall));
    for (x, y, pixel) in picture.enumerate_pixels_mut() {
        let (px, py) = (2 * i64::from(x) + 1, 2 * i64::from(y) + 1);
        let dx = if px < start { start - px } else { (px - end).max(0) };
        let dy = py - middle;
        if dx * dx + dy * dy <= middle * middle {
            *pixel = RED;
        }
    }
}

fn fill(picture: &mut RgbaImage, left: u32, top: u32, side: u32) {
    for y in top..top + side {
        for x in left..left + side {
            if let Some(pixel) = picture.get_pixel_mut_checked(x, y) {
                *pixel = WHITE;
            }
        }
    }
}

#[cfg(test)]
mod tests;
