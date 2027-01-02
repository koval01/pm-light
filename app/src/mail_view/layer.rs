//! What WebKit's layer does for the mail's page on macOS: its corners follow the panel's, and a picture of it stands in
//! its place while something the toolkit draws covers it. Elsewhere neither is done.

use crate::App;
use wry::WebView;

/// A picture of the page as it stands, handed to `then` on the window's thread. False when none can be asked for.
#[cfg(target_os = "macos")]
#[expect(unsafe_code, reason = "a debt, counted in tests/structure.rs: AppKit and WebKit calls objc2 marks unsafe")]
pub(super) fn snapshot(view: &WebView, then: fn(Option<slint::SharedPixelBuffer<slint::Rgba8Pixel>>)) -> bool {
    use objc2_app_kit::NSImage;
    use objc2_foundation::NSError;
    use wry::WebViewExtMacOS;

    let done = block2::RcBlock::new(move |image: *mut NSImage, _error: *mut NSError| {
        // Safety: WebKit hands an image or nothing, and it lives for this call.
        // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage
        let picture = unsafe { image.as_ref() }.and_then(pixels_of);
        then(picture);
    });
    // Safety: the page's own view, on the window's thread; no configuration means the whole page, and the block is held
    // by WebKit until it is called.
    // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage
    unsafe { view.webview().takeSnapshotWithConfiguration_completionHandler(None, &done) };
    true
}

/// An `NSImage` as pixels: through PNG, which every image of AppKit can become.
#[cfg(target_os = "macos")]
#[expect(unsafe_code, reason = "a debt, counted in tests/structure.rs: AppKit and WebKit calls objc2 marks unsafe")]
fn pixels_of(image: &objc2_app_kit::NSImage) -> Option<slint::SharedPixelBuffer<slint::Rgba8Pixel>> {
    use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep};
    use objc2_foundation::NSDictionary;

    let bitmap = NSBitmapImageRep::imageRepWithData(&*image.TIFFRepresentation()?)?;
    // Safety: no properties are asked for, so none can be of a wrong type.
    // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage
    let png = unsafe { bitmap.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new()) }?;
    let decoded = image::load_from_memory(&png.to_vec()).ok()?.to_rgba8();
    let (width, height) = decoded.dimensions();
    Some(slint::SharedPixelBuffer::clone_from_slice(decoded.as_raw(), width, height))
}

#[cfg(not(target_os = "macos"))]
pub(super) const fn snapshot(_view: &WebView, _then: fn(Option<slint::SharedPixelBuffer<slint::Rgba8Pixel>>)) -> bool {
    false
}

/// In drafts there are no reply buttons, so the page reaches the panel's lower right corner and would
/// square it off. Anywhere else it has no corner to follow.
#[cfg(target_os = "macos")]
pub(super) fn round_the_corner(view: &WebView, app: &App) {
    use objc2_quartz_core::CACornerMask;

    const RADIUS: f64 = 14.0;
    let radius = if app.get_folder_id() == "drafts" { RADIUS } else { 0.0 };
    // A webview's layer is flipped, so its largest Y is the bottom.
    round(view, CACornerMask::LayerMaxXMaxYCorner, radius);
}

#[cfg(not(target_os = "macos"))]
pub(super) const fn round_the_corner(_view: &WebView, _app: &App) {}

/// A page that reaches the bottom of a sheet would square off its corners.
#[cfg(target_os = "macos")]
pub fn round_lower_corners(view: &WebView, radius: f64) {
    use objc2_quartz_core::CACornerMask;

    round(view, CACornerMask::LayerMinXMaxYCorner | CACornerMask::LayerMaxXMaxYCorner, radius);
}

#[cfg(not(target_os = "macos"))]
pub const fn round_lower_corners(_view: &WebView, _radius: f64) {}

#[cfg(target_os = "macos")]
fn round(view: &WebView, corners: objc2_quartz_core::CACornerMask, radius: f64) {
    use wry::WebViewExtMacOS;

    let page = view.webview();
    page.setWantsLayer(true);
    if let Some(layer) = page.layer() {
        layer.setCornerRadius(radius);
        layer.setMaskedCorners(corners);
        layer.setMasksToBounds(true);
    }
}
