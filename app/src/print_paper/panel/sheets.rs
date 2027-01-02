//! What the print panel shows and prints: the laid out sheets, each from the corner of its paper. `PDFKit`'s own printing
//! centres a file on what the printer can reach, which moved the marks by millimetres.

#![expect(unsafe_code, reason = "a debt, counted in tests/structure.rs: a view of our own, and PDFKit's calls")]

use super::{super::file_for, Job, paper};
use crate::{actions, toasts};
use objc2::{
    AnyThread as _, DefinedClass as _, MainThreadMarker, MainThreadOnly, define_class, msg_send, rc::Retained,
};
use objc2_app_kit::{NSGraphicsContext, NSPrintOperation, NSView};
use objc2_foundation::{NSData, NSInteger, NSPoint, NSRange, NSRect, NSSize};
use objc2_pdf_kit::{PDFDisplayBox, PDFDocument, PDFPage};
use pm_light_core::{page::STACK, print::paper::Paper};
use std::cell::RefCell;

struct Laid {
    size: NSSize,
    /// Nothing for a paper the document could not be laid out for: one empty sheet stands for it.
    file: Option<Retained<PDFDocument>>,
}

pub struct Kept {
    job: Job,
    laid: RefCell<Laid>,
}

define_class!(
    // SAFETY: what is overridden are the methods `NSView` has for printing, and `Sheets` does not implement `Drop`.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "PMLightPrintSheets"]
    #[ivars = Kept]
    pub struct Sheets;

    impl Sheets {
        /// Asked for anew whenever the paper changes in the panel.
        #[unsafe(method(knowsPageRange:))]
        fn knows_page_range(&self, range: *mut NSRange) -> bool {
            if let Some(size) = self.chosen() {
                self.lay_out(size);
            }
            let laid = self.ivars().laid.borrow();
            self.setFrameSize(laid.size);
            // Safety: the system gives a place for the answer, and one it did not give is left alone.
            // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage
            let answer = unsafe { range.as_mut() };
            // Safety: a call without arguments.
            // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage
            let count = laid.file.as_ref().map_or(1, |file| unsafe { file.pageCount() });
            answer.map(|range| *range = NSRange::new(1, count)).is_some()
        }

        /// Every sheet has the same place, and which one is drawn there the operation tells.
        #[unsafe(method(rectForPage:))]
        fn rect_for_page(&self, _: NSInteger) -> NSRect {
            NSRect::new(NSPoint::ZERO, self.ivars().laid.borrow().size)
        }

        /// The upper left corner of the paper.
        #[unsafe(method(locationOfPrintRect:))]
        fn location_of_print_rect(&self, rect: NSRect) -> NSPoint {
            NSPoint::new(0.0, self.chosen().map_or(0.0, |size| size.height - rect.size.height))
        }

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _: NSRect) {
            let (Some(page), Some(context)) = (self.page(), NSGraphicsContext::currentContext()) else { return };
            // Safety: both are alive here, and the page's document is kept beside it.
            // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage
            unsafe { page.drawWithBox_toContext(PDFDisplayBox::MediaBox, &context.CGContext()) };
        }
    }
);

impl Sheets {
    pub fn new(thread: MainThreadMarker, job: Job, file: &[u8], paper: Paper) -> Result<Retained<Self>, Job> {
        let Some(file) = read(file) else { return Err(job) };
        let size = NSSize::new(paper.width, paper.height);
        let made = Self::alloc(thread).set_ivars(Kept { job, laid: RefCell::new(Laid { size, file: Some(file) }) });
        // Safety: `initWithFrame:` is `NSView`'s own, takes a rectangle and gives the view back.
        // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage
        Ok(unsafe { msg_send![super(made), initWithFrame: NSRect::new(NSPoint::ZERO, size)] })
    }

    fn chosen(&self) -> Option<NSSize> {
        NSPrintOperation::currentOperation(self.mtm()).map(|operation| operation.printInfo().paperSize())
    }

    /// The panel waits for its pages, so this does as well. A paper the document does not fit on gets an empty sheet,
    /// not the sheets of another paper: told of no page at all, the system never ends the printing.
    fn lay_out(&self, size: NSSize) {
        let Kept { job, laid } = self.ivars();
        if laid.borrow().size == size || !job.wanted() {
            return;
        }
        let (document, options) = (&job.document, &job.options);
        let file = std::thread::scope(|scope| {
            let work = move || file_for(document, options, paper(size));
            let thread = std::thread::Builder::new().name("printout".into()).stack_size(STACK);
            thread.spawn_scoped(scope, work).ok()?.join().ok()?
        });
        let file = file.and_then(|file| read(&file));
        if file.is_some() {
            log::info!("the printout was laid out for another paper");
        } else {
            log::warn!("the printout could not be laid out for the paper chosen");
            actions::toast(toasts::FAILED);
        }
        laid.replace(Laid { size, file });
    }

    /// The sheet to draw now. None once the mailbox closed: the panel may still be open, and shows no mail then.
    fn page(&self) -> Option<Retained<PDFPage>> {
        let Kept { job, laid } = self.ivars();
        if !job.wanted() {
            return None;
        }
        let number = NSPrintOperation::currentOperation(self.mtm())?.currentPage();
        let index = usize::try_from(number).ok()?.checked_sub(1)?;
        let laid = laid.borrow();
        // Safety: an index past the last page is answered with nothing.
        // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage
        laid.file.as_ref().and_then(|file| unsafe { file.pageAtIndex(index) })
    }
}

fn read(file: &[u8]) -> Option<Retained<PDFDocument>> {
    let data = NSData::with_bytes(file);
    // Safety: the data is a whole file of ours, and PDFKit answers with nothing when it cannot read it.
    // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage
    unsafe { PDFDocument::initWithData(PDFDocument::alloc(), &data) }
}
