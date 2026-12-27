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
use std::cell::Cell;

#[cfg(target_os = "macos")]
mod panel;
#[cfg(target_os = "linux")]
mod portal;
#[cfg(target_os = "macos")]
use panel as system;
#[cfg(target_os = "linux")]
use portal as system;

thread_local! {
    /// Numbers the printouts asked for: one that was laid out after the mailbox closed is not shown.
    static ASKED: Cell<u64> = const { Cell::new(0) };
}

struct Job {
    document: PrintDocument,
    options: PrintOptions,
    asked: u64,
}

/// The mailbox closed: what is still being laid out is not printed.
pub fn forget() {
    ASKED.set(ASKED.get().wrapping_add(1));
}

/// On the window's thread.
pub fn print(document: PrintDocument) {
    if checks::refuses("the system's print panel") {
        return;
    }
    forget();
    system::print(Job { document, options: preferences::get().print, asked: ASKED.get() });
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
            let Some(app) = actions::main_window().filter(|_| ASKED.get() == self.asked) else { return };
            if !file.is_some_and(|file| show(&app, &file)) {
                log::info!("printing by the web engine");
                print_view::print(&app, self.document);
            }
        });
    }
}
