//! Pixels as each system's engine gives them and its clipboard takes them.

/// The picture in an answer of `DevTools`, `{"data": "<base64 PNG>"}`. Nothing for anything else.
#[cfg(any(target_os = "windows", test))]
#[must_use]
pub fn png_of_devtools(answer: &str) -> Option<Vec<u8>> {
    use base64::Engine as _;

    let answer: serde_json::Value = serde_json::from_str(answer).ok()?;
    let png = base64::engine::general_purpose::STANDARD.decode(answer.get("data")?.as_str()?).ok()?;
    png.starts_with(b"\x89PNG").then_some(png)
}

/// A device-independent bitmap, as Windows' clipboard takes one: a 40-byte header, then rows of blue, green, red and
/// a spare byte, from the bottom row up.
#[cfg(any(target_os = "windows", test))]
#[must_use]
pub fn dib(picture: &image::RgbaImage) -> Vec<u8> {
    let (width, height) = picture.dimensions();
    let mut out = Vec::with_capacity(40 + picture.as_raw().len());
    out.extend_from_slice(&40_u32.to_le_bytes());
    out.extend_from_slice(&i32::try_from(width).unwrap_or(0).to_le_bytes());
    out.extend_from_slice(&i32::try_from(height).unwrap_or(0).to_le_bytes());
    out.extend_from_slice(&1_u16.to_le_bytes());
    out.extend_from_slice(&32_u16.to_le_bytes());
    // `BI_RGB`, then the size, which may be 0 for it, the resolution and the palette, all unused.
    out.extend_from_slice(&[0; 24]);
    for row in picture.rows().rev() {
        for pixel in row {
            let [red, green, blue, _] = pixel.0;
            out.extend_from_slice(&[blue, green, red, 0]);
        }
    }
    out
}

/// How many rows of a full document drawn `pixels_wide` across keep it within `points_high` points of a page
/// `points_wide` across: WebKitGTK draws the whole document, past where the picture is cut.
#[cfg(any(target_os = "linux", test))]
#[must_use]
pub fn kept_rows(rows: i32, pixels_wide: i32, points_wide: f64, points_high: f64) -> i32 {
    if pixels_wide <= 0 || points_wide.is_nan() || points_wide <= 0.0 || !points_high.is_finite() {
        return rows;
    }
    let wanted = (points_high * f64::from(pixels_wide) / points_wide).ceil();
    if wanted >= f64::from(rows) { rows } else { format!("{:.0}", wanted.max(1.0)).parse().unwrap_or(rows) }
}

/// Cairo's `ARGB32`, premultiplied, in the machine's order (blue first on every system the app runs on), as plain
/// RGBA. Nothing when the sizes do not fit the data.
#[cfg(any(target_os = "linux", test))]
#[must_use]
pub fn rgba_of_argb32(data: &[u8], width: i32, height: i32, stride: i32) -> Option<image::RgbaImage> {
    let (width, height, stride) =
        (u32::try_from(width).ok()?, u32::try_from(height).ok()?, usize::try_from(stride).ok()?);
    let row_bytes = usize::try_from(width).ok()?.checked_mul(4)?;
    if width == 0 || height == 0 || stride < row_bytes {
        return None;
    }
    let mut picture = image::RgbaImage::new(width, height);
    for (y, row) in picture.rows_mut().enumerate() {
        let start = y.checked_mul(stride)?;
        let source = data.get(start..start.checked_add(row_bytes)?)?;
        let (quads, _) = source.as_chunks::<4>();
        for (pixel, [blue, green, red, alpha]) in row.zip(quads) {
            let straight = |channel: u8| {
                if *alpha == 0 {
                    0
                } else {
                    u8::try_from((u16::from(channel) * 255 + u16::from(*alpha) / 2) / u16::from(*alpha)).unwrap_or(255)
                }
            };
            pixel.0 = [straight(*red), straight(*green), straight(*blue), *alpha];
        }
    }
    Some(picture)
}

#[cfg(test)]
mod tests;
