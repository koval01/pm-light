//! Prints without a web engine: the document is laid out here, as a PDF of the paper's own size, and the system is given
//! that file. A document Blitz does not take whole is printed by a webview instead, as is one with codes on it
//! (`print_view.rs`).

use crate::{App, actions, checks, guard, preferences, print_view, toasts};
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
pub fn print(app: &App, document: PrintDocument) {
    if checks::refuses("the system's print panel") {
        return;
    }
    print_view::forget();
    let options = preferences::get().print;
    system::print(Job { document, options, asked: print_view::asked(), app: app.as_weak() });
}

impl Job {
    /// Lays the document out on a thread of its own and calls `then` there.
    fn lay_out(self, paper: Paper, then: impl FnOnce(Self, Option<Vec<u8>>) + Send + 'static) {
        let work = move || {
            let file =
                guard::contain("a printout", || on_paper(&self.document, &self.options, paper, &Fonts::system()));
            crate::memory::give_back();
            then(self, file.flatten());
        };
        if std::thread::Builder::new().name("printout".into()).stack_size(STACK).spawn(work).is_err() {
            actions::toast(toasts::FAILED);
        }
    }

    /// Hands the laid out file to `show` on the window's thread, and prints by a webview when there is none or it was
    /// not taken.
    fn finish(self, file: Option<Vec<u8>>, show: impl FnOnce(&App, &[u8]) -> bool + Send + 'static) {
        let _ = slint::invoke_from_event_loop(move || {
            let Some(app) = self.app.upgrade().filter(|_| print_view::asked() == self.asked) else { return };
            if !file.is_some_and(|file| show(&app, &file)) {
                log::info!("printing by the web engine");
                print_view::by_engine(&app, self.document);
            }
        });
    }
}
