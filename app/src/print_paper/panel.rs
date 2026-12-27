//! macOS: the PDF goes into the system's own print panel through `PDFKit`, as Preview does it.

use super::Job;
use crate::{App, modal};
use objc2::{AnyThread as _, MainThreadMarker};
use objc2_app_kit::NSPrintInfo;
use objc2_foundation::{NSCopying as _, NSData, NSString};
use objc2_pdf_kit::{PDFDocument, PDFPrintScalingMode};
use pm_light_core::print::paper::Paper;
use slint::ComponentHandle as _;

/// For the paper the system prints on unless told otherwise. The panel may still choose another.
pub fn print(job: Job) {
    let size = NSPrintInfo::sharedPrintInfo().paperSize();
    job.lay_out(Paper { width: size.width, height: size.height }, |job, file| job.finish(file, show));
}

/// Puts the panel up as a sheet of the window. The operation keeps the file for as long as it is there.
fn show(app: &App, file: &[u8]) -> bool {
    let (Some(thread), Some(window)) = (MainThreadMarker::new(), modal::native_window(app.window())) else {
        return false;
    };
    let data = NSData::with_bytes(file);
    // The file has its margins already, and is to land on the paper as it is.
    let info = NSPrintInfo::sharedPrintInfo().copy();
    info.setTopMargin(0.0);
    info.setBottomMargin(0.0);
    info.setLeftMargin(0.0);
    info.setRightMargin(0.0);
    // Safety: the data is a whole file of ours, and PDFKit answers with nothing when it cannot read it.
    // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage
    let document = unsafe { PDFDocument::initWithData(PDFDocument::alloc(), &data) };
    let Some(document) = document else { return false };
    let (info, scale) = (Some(&*info), PDFPrintScalingMode::PageScaleNone);
    // Safety: a call without pointers, on the main thread, as its marker shows.
    // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage
    let made = unsafe { document.printOperationForPrintInfo_scalingMode_autoRotate(info, scale, false, thread) };
    let Some(operation) = made else { return false };
    // Not the subject: a queue is read by others.
    operation.setJobTitle(Some(&NSString::from_str("PM Light")));
    // Safety: no delegate is named, so there is no selector to be wrong and nothing to be handed on.
    // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage
    unsafe {
        operation.runOperationModalForWindow_delegate_didRunSelector_contextInfo(
            &window,
            None,
            None,
            std::ptr::null_mut(),
        );
    }
    true
}
