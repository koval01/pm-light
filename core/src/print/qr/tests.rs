use super::*;

#[test]
fn a_code_on_screen_has_its_quiet_zone_and_dark_modules() {
    let (pixels, side) = qr_pixels("otpauth://totp/a?secret=B", 4).unwrap();
    assert_eq!(pixels.len(), (side * side * 4) as usize);
    assert_eq!(&pixels[..4], &[255, 255, 255, 255]);
    assert!(pixels.as_chunks::<4>().0.iter().any(|pixel| pixel[0] == 0));
    assert!(pixels.as_chunks::<4>().0.iter().all(|pixel| pixel[3] == 255));
}
