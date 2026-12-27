//! Prints without a web engine: the document is laid out here, as a PDF of the paper's own size, and the system is given
//! that file. A document Blitz does not take whole is printed by a webview instead, as is one with codes on it
//! (`print_view.rs`).

use crate::{App, actions, checks, guard, print_view, toasts};
use pm_light_core::{
    page::{Fonts, STACK},
    print::{
        PrintDocument, PrintOptions,
        paper::{Paper, on_paper},
    },
};
use slint::ComponentHandle as _;

#[cfg(target_os = "macos")]
mod panel;
#[cfg(target_os = "linux")]
mod portal;
#[cfg(target_os = "macos")]
use panel as system;
#[cfg(target_os = "linux")]
use portal as system;

struct Job {
    document: PrintDocument,
    options: PrintOptions,
    /// One that was laid out after the mailbox closed, or after another was asked for, is not shown.
    asked: u64,
    app: slint::Weak<App>,
}

/// On the window's thread.
pub fn print(app: &App, document: PrintDocument, options: PrintOptions) {
    if checks::refuses("the system's print panel") {
        return;
    }
    print_view::forget();
    // One the engine still prepares would put its panel up over this one.
    print_view::go_away();
    system::print(Job { document, options, asked: print_view::asked(), app: app.as_weak() });
}

/// On a thread with a stack of its own: Blitz goes deep into a page.
fn file_for(document: &PrintDocument, options: &PrintOptions, paper: Paper) -> Option<Vec<u8>> {
    let file = guard::contain("a printout", || on_paper(document, options, paper, &Fonts::system()));
    crate::memory::give_back();
    file.flatten()
}

impl Job {
    /// Not once the mailbox closed or another printout was asked for. On the window's thread.
    fn wanted(&self) -> bool {
        print_view::asked() == self.asked
    }

    /// Lays the document out on a thread of its own and calls `then` there.
    fn lay_out(self, paper: Paper, then: impl FnOnce(Self, Option<Vec<u8>>) + Send + 'static) {
        let work = move || {
            let file = file_for(&self.document, &self.options, paper);
            then(self, file);
        };
        if std::thread::Builder::new().name("printout".into()).stack_size(STACK).spawn(work).is_err() {
            actions::toast(toasts::FAILED);
        }
    }

    /// Hands the laid out file to `show` on the window's thread, and prints by a webview when there is none or it is
    /// given back.
    fn finish(self, file: Option<Vec<u8>>, show: impl FnOnce(&App, Self, &[u8]) -> Result<(), Self> + Send + 'static) {
        let _ = slint::invoke_from_event_loop(move || {
            let Some(app) = self.app.upgrade().filter(|_| self.wanted()) else { return };
            let shown = match file {
                Some(file) => show(&app, self, &file),
                None => Err(self),
            };
            if let Err(job) = shown {
                log::info!("printing by the web engine");
                print_view::by_engine(&app, job.document);
            }
        });
    }
}
