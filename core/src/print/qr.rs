//! Codes drawn for the screen.

use qrcode::{EcLevel, QrCode};

/// A code as pixels for the screen, with its quiet zone: black on white, four bytes each.
#[must_use]
pub fn qr_pixels(text: &str, module: u32) -> Option<(Vec<u8>, u32)> {
    const QUIET_MODULES: u32 = 4;
    let code = QrCode::with_error_correction_level(text, EcLevel::M).ok()?;
    let width = u32::try_from(code.width()).ok()?;
    let side = (width + QUIET_MODULES * 2) * module;
    let colors = code.to_colors();
    let mut pixels = vec![255_u8; (side * side * 4) as usize];
    for (at, pixel) in pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let at = u32::try_from(at).ok()?;
        let (x, y) = ((at % side) / module, (at / side) / module);
        let inside = x >= QUIET_MODULES && y >= QUIET_MODULES && x < width + QUIET_MODULES && y < width + QUIET_MODULES;
        if inside {
            let place = ((y - QUIET_MODULES) * width + (x - QUIET_MODULES)) as usize;
            if colors.get(place).is_some_and(|color| *color == qrcode::Color::Dark) {
                pixel[..3].fill(0);
            }
        }
    }
    Some((pixels, side))
}

#[cfg(test)]
mod tests;
