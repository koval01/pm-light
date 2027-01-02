//! macOS: the sheets go into the system's own print panel, where the person chooses the paper.

#![expect(unsafe_code, reason = "a debt, counted in tests/structure.rs: a call objc2 marks unsafe")]

use super::Job;
use crate::{App, modal};
use objc2::MainThreadMarker;
use objc2_app_kit::{NSPrintInfo, NSPrintOperation, NSPrintPanelOptions};
use objc2_foundation::{NSCopying as _, NSSize, NSString};
use pm_light_core::print::paper::Paper;
use slint::ComponentHandle as _;

mod sheets;
use sheets::Sheets;

/// For the paper the system prints on unless told otherwise, away from the window's thread: a long mail takes a while.
pub fn print(job: Job) {
    let paper = paper(NSPrintInfo::sharedPrintInfo().paperSize());
    job.lay_out(paper, move |job, file| job.finish(file, move |app, job, file| show(app, job, file, paper)));
}

/// The paper as it is printed on: a turned one has its sides exchanged already.
const fn paper(size: NSSize) -> Paper {
    Paper { width: size.width, height: size.height }
}

/// Puts the panel up as a sheet of the window. The operation keeps the document for as long as it is there.
fn show(app: &App, job: Job, file: &[u8], paper: Paper) -> Result<(), Job> {
    let (Some(thread), Some(window)) = (MainThreadMarker::new(), modal::native_window(app.window())) else {
        return Err(job);
    };
    let sheets = Sheets::new(thread, job, file, paper)?;
    // The sheets have their margins already.
    let info = NSPrintInfo::sharedPrintInfo().copy();
    info.setTopMargin(0.0);
    info.setBottomMargin(0.0);
    info.setLeftMargin(0.0);
    info.setRightMargin(0.0);
    let operation = NSPrintOperation::printOperationWithView_printInfo(&sheets, &info);
    // Not the subject: a queue is read by others.
    operation.setJobTitle(Some(&NSString::from_str("PM Light")));
    let panel = operation.printPanel();
    panel.setOptions(panel.options() | NSPrintPanelOptions::ShowsPaperSize | NSPrintPanelOptions::ShowsOrientation);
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
    Ok(())
}
