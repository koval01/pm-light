//! WebKit makes a PDF of the whole page, out of sight as the page is, and AppKit draws that PDF into pixels. A
//! snapshot would hold only what a view on screen shows.

#![expect(unsafe_code, reason = "a debt, counted in tests/structure.rs: AppKit and WebKit calls objc2 marks unsafe")]

use super::{SCALE, scale_for};
use crate::App;
use objc2::{AnyThread, rc::Retained, runtime::AnyObject};
use objc2_app_kit::{
    NSBezierPath, NSBitmapImageFileType, NSBitmapImageRep, NSColor, NSGraphicsContext, NSPDFImageRep, NSPasteboard,
    NSSharingServicePicker,
};
use objc2_foundation::{NSArray, NSData, NSDictionary, NSError, NSPoint, NSRect, NSRectEdge, NSSize, NSString, NSURL};
use std::{cell::RefCell, path::Path, ptr::null_mut};
use wry::{WebView, WebViewExtMacOS};

pub const CAN_SHARE: bool = true;
/// WebKit lays out and prints a page that is not shown.
pub const DRAWS_HIDDEN: bool = true;
/// The spot, from the mail's top right corner: below the toolbar's More, where the menu was asked for.
const FROM_RIGHT: f64 = 60.0;

thread_local! {
    /// The menu for sharing, held while it is open: AppKit does not hold it.
    static PICKER: RefCell<Option<Retained<NSSharingServicePicker>>> = const { RefCell::new(None) };
}

/// The page as PNG, handed to `then` on the window's thread. False when it cannot be asked for.
pub fn capture(view: &WebView, _width: f64, _height: f64, then: impl FnOnce(Option<Vec<u8>>) + 'static) -> bool {
    let then = RefCell::new(Some(then));
    let done = block2::RcBlock::new(move |data: *mut NSData, _error: *mut NSError| {
        // Safety: WebKit hands its data or nothing, alive for this call.
        // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage
        let png = unsafe { data.as_ref() }.and_then(drawn);
        if let Some(then) = then.borrow_mut().take() {
            then(png);
        }
    });
    // Safety: the page's own view, on the window's thread. No configuration is the whole page, and WebKit holds the block
    // until it is called.
    // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage
    unsafe { view.webview().createPDFWithConfiguration_completionHandler(None, &done) };
    true
}

/// The first page of a PDF drawn into pixels, on white, at the scale its size allows. Nothing for what is not one.
pub fn drawn(pdf: &NSData) -> Option<Vec<u8>> {
    let rep = NSPDFImageRep::imageRepWithData(pdf)?;
    let bounds = rep.bounds();
    let (width, height) = (bounds.size.width, bounds.size.height);
    if rep.pageCount() < 1 || !(width >= 1.0 && height >= 1.0) {
        return None;
    }
    let scale = scale_for(width, height);
    let bitmap = empty_bitmap(pixels(width * scale)?, pixels(height * scale)?)?;
    bitmap.setSize(NSSize::new(width, height));
    let context = NSGraphicsContext::graphicsContextWithBitmapImageRep(&bitmap)?;
    let whole = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(width, height));
    // Made current for this thread only, and put back below: nothing between the two can leave early.
    NSGraphicsContext::saveGraphicsState_class();
    NSGraphicsContext::setCurrentContext(Some(&context));
    NSColor::whiteColor().setFill();
    NSBezierPath::fillRect(whole);
    rep.drawInRect(whole);
    context.flushGraphics();
    NSGraphicsContext::restoreGraphicsState_class();
    // Safety: no properties are asked for, so none can be of a wrong type.
    // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage
    let png = unsafe { bitmap.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new()) }?;
    Some(png.to_vec())
}

/// A bitmap of eight-bit RGBA, its memory AppKit's own.
fn empty_bitmap(wide: isize, high: isize) -> Option<Retained<NSBitmapImageRep>> {
    let space = NSString::from_str("NSDeviceRGBColorSpace");
    // Safety: with no planes given AppKit makes the memory itself, of the size the other numbers say.
    // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage
    unsafe {
        NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(), null_mut(), wide, high, 8, 4, true, false, &space, 0, 0,
        )
    }
}

fn pixels(points: f64) -> Option<isize> {
    let rounded = points.round();
    // Within `TALLEST` times `SCALE`, far inside an `isize`.
    (1.0..=super::TALLEST * SCALE).contains(&rounded).then(|| format!("{rounded:.0}").parse().ok()).flatten()
}

fn data_of(bytes: &[u8]) -> Retained<NSData> {
    NSData::with_bytes(bytes)
}

/// Onto the clipboard as PNG. A program that reads only TIFF gets one from the pasteboard itself.
pub fn copy(png: &[u8]) -> bool {
    put(&NSPasteboard::generalPasteboard(), &data_of(png))
}

fn put(board: &NSPasteboard, png: &NSData) -> bool {
    board.clearContents();
    board.setData_forType(Some(png), &NSString::from_str("public.png"))
}

/// For the check: onto a pasteboard of its own, never the person's, and back as it went on.
pub fn copy_checked(png: &[u8]) -> bool {
    put_and_read_back(png).is_some_and(|(read, _)| read == png)
}

/// What a pasteboard of its own holds as PNG, and whether it offers TIFF too: the general one is the person's.
pub fn put_and_read_back(png: &[u8]) -> Option<(Vec<u8>, bool)> {
    let board = NSPasteboard::pasteboardWithUniqueName();
    let placed = put(&board, &data_of(png));
    let read = board.dataForType(&NSString::from_str("public.png"));
    let tiff = board.dataForType(&NSString::from_str("public.tiff"));
    board.clearContents();
    placed.then(|| read.map(|read| (read.to_vec(), tiff.is_some()))).flatten()
}

/// The system's menu for sharing, with the picture's file, below the mail's toolbar.
pub fn share(app: &App, path: &Path) -> bool {
    use slint::ComponentHandle;

    let Some(view) = crate::modal::native_window(app.window()).and_then(|window| window.contentView()) else {
        return false;
    };
    let Some(path) = path.to_str() else { return false };
    let items =
        NSArray::from_retained_slice(&[Retained::<AnyObject>::from(NSURL::fileURLWithPath(&NSString::from_str(path)))]);
    // Safety: the list holds one file's address, a kind the menu takes.
    // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage
    let picker = unsafe { NSSharingServicePicker::initWithItems(NSSharingServicePicker::alloc(), &items) };
    let (x, y) = (f64::from(app.get_body_x() + app.get_body_width()) - FROM_RIGHT, f64::from(app.get_body_y()));
    // The menu opens below its spot, which is the larger y in a flipped view.
    let (at, edge) =
        if view.isFlipped() { (y, NSRectEdge::MaxY) } else { (view.bounds().size.height - y, NSRectEdge::MinY) };
    let spot = NSRect::new(NSPoint::new(x.max(0.0), at), NSSize::new(1.0, 1.0));
    picker.showRelativeToRect_ofView_preferredEdge(spot, &view, edge);
    PICKER.set(Some(picker));
    true
}
