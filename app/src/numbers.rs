//! Numbers between counts and drawing. A cast can lose a sign or digits, so each kind is done here,
//! once, within the range it is used in.

/// A pixel count as a drawing number. Pictures here stay far below 65 536 pixels a side, where
/// every whole number is exact in an `f32`.
pub fn float(count: u32) -> f32 {
    f32::from(u16::try_from(count).unwrap_or(u16::MAX))
}

/// The same for a count of things, such as letters in an address.
pub fn float_of(count: usize) -> f32 {
    f32::from(u16::try_from(count).unwrap_or(u16::MAX))
}

/// A colour channel from a drawing number, held to a byte's range first.
pub const fn channel(value: f32) -> u8 {
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "clamped to 0..=255 just before")]
    let byte = value.round().clamp(0.0, 255.0) as u8;
    byte
}

/// A length in pixels from a drawing number, held to what a picture here can be.
pub fn pixels(value: f32) -> u32 {
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "clamped to 0..=65535 just before")]
    let whole = value.round().clamp(0.0, f32::from(u16::MAX)) as u32;
    whole
}

/// A row of a page as the screen has it, from where a movement is: pages reach far past `pixels`.
pub fn row(value: f64) -> u32 {
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "clamped to 0..=u32::MAX just before")]
    let whole = value.round().clamp(0.0, f64::from(u32::MAX)) as u32;
    whole
}

/// A scale factor, a few pixels to a point, as the toolkit takes it: well inside an `f32`.
pub fn scale(value: f64) -> f32 {
    #[expect(clippy::cast_possible_truncation, reason = "clamped to 1/64..=64 just before, far inside an f32")]
    let narrow = value.clamp(1.0 / 64.0, 64.0) as f32;
    narrow
}

/// A place on the screen in whole pixels, such as the pointer's: a screen is far smaller than ±65 535 pixels, and
/// anything past that, or no number at all, is held to it.
#[cfg(any(target_os = "linux", test))]
pub const fn place(value: f64) -> i32 {
    let held = if value.is_nan() { 0.0 } else { value.round().clamp(-65_535.0, 65_535.0) };
    #[expect(clippy::cast_possible_truncation, reason = "rounded and clamped to ±65535 just before")]
    let whole = held as i32;
    whole
}

/// A size to show, to three digits: past 2^53 bytes the last ones do not matter.
#[expect(clippy::cast_precision_loss, reason = "a size is shown to three digits")]
pub const fn approximate(count: u64) -> f64 {
    count as f64
}

/// How much of `whole` is used, from nothing to all of it, for a bar.
pub fn share(used: u64, whole: u64) -> f32 {
    if whole == 0 {
        return 0.0;
    }
    #[expect(clippy::cast_possible_truncation, reason = "a fraction between 0 and 1, drawn as a bar")]
    let fraction = (approximate(used) / approximate(whole)).clamp(0.0, 1.0) as f32;
    fraction
}

#[cfg(test)]
mod tests;
