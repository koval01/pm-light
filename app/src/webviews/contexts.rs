//! Where webviews keep what they must write. With no folder given, WebView2 makes one beside the
//! program, which cannot be written under Program Files, so no mail would open, and would leave its
//! cache outside what quitting erases. Both folders live in the cache folder `guard` empties.
//!
//! WebView2 shares a folder only between webviews made with the same environment options. Ours all
//! use wry's defaults, and Proton's page gets a folder of its own anyway, so that its cookies never
//! sit beside a mail.
//!
//! On Linux none of the two is used. Every webview is incognito, and so has a context of its own there, which goes with
//! it. One with a folder, kept beside it, would hold WebKitGTK's network process alive to the end of the program.

#[cfg(not(target_os = "linux"))]
pub use kept::{PAGES, PROTON, with_context};
#[cfg(target_os = "linux")]
pub use own::{PAGES, PROTON, with_context};

#[cfg(not(target_os = "linux"))]
mod kept {
    use std::{cell::RefCell, path::PathBuf, thread::LocalKey};
    use wry::{WebContext, WebViewBuilder};

    thread_local! {
        pub static PAGES: RefCell<WebContext> = RefCell::new(WebContext::new(folder("pages")));
        pub static PROTON: RefCell<WebContext> = RefCell::new(WebContext::new(folder("proton")));
    }

    fn folder(name: &str) -> Option<PathBuf> {
        Some(dirs::cache_dir()?.join(crate::guard::IDENTIFIER).join("webview").join(name))
    }

    pub fn with_context<T>(
        context: &'static LocalKey<RefCell<WebContext>>,
        make: impl FnOnce(WebViewBuilder<'_>) -> T,
    ) -> T {
        context.with(|context| {
            if let Ok(mut context) = context.try_borrow_mut() {
                make(WebViewBuilder::new_with_web_context(&mut context))
            } else {
                log::warn!("a webview was made without its data folder");
                make(WebViewBuilder::new())
            }
        })
    }
}

#[cfg(target_os = "linux")]
mod own {
    use wry::WebViewBuilder;

    /// Nothing is kept: only a name for what the webview is for, as on the other systems.
    pub struct Nothing;
    pub static PAGES: Nothing = Nothing;
    pub static PROTON: Nothing = Nothing;

    /// The memory a page's process is meant to live within, in megabytes. WebKitGTK frees what it can spare from a
    /// third of it on. Measured on Ubuntu 24.04 with thirty mails of one large picture each: 222 MB held with this
    /// limit and 535 without, the mails loaded in the same time and the processor no busier.
    const PAGE_MEMORY: u32 = 250;

    pub fn with_context<T>(_context: &'static Nothing, make: impl FnOnce(WebViewBuilder<'_>) -> T) -> T {
        // Before the webview's context exists: WebKitGTK takes its sandbox and its limit no later.
        super::super::confined::turn_on();
        wry::limit_web_processes(PAGE_MEMORY);
        make(WebViewBuilder::new().with_incognito(true))
    }
}
