//! Where webviews keep what they must write. With no folder given, WebView2 makes one beside the
//! program, which cannot be written under Program Files, so no mail would open, and would leave its
//! cache outside what quitting erases. Both folders live in the cache folder `guard` empties.
//!
//! WebView2 shares a folder only between webviews made with the same environment options. Ours all
//! use wry's defaults, and Proton's page gets a folder of its own anyway, so that its cookies never
//! sit beside a mail.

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
    // Before the first context exists: WebKitGTK takes its sandbox no later.
    #[cfg(target_os = "linux")]
    super::confined::turn_on();
    context.with(|context| {
        if let Ok(mut context) = context.try_borrow_mut() {
            make(WebViewBuilder::new_with_web_context(&mut context))
        } else {
            log::warn!("a webview was made without its data folder");
            make(WebViewBuilder::new())
        }
    })
}
