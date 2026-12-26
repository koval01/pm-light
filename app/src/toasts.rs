//! The notes at the bottom of the window, by number, which `app.slint` turns into words. Every
//! number lives here, so that two places can never mean different things by one, as a folder that
//! failed to save once said "Sender blocked". `tests/toasts.rs` holds the two sides together.

pub const FAILED: i32 = 1;
pub const BLOCKED: i32 = 2;
pub const SAVED: i32 = 3;
pub const SENT: i32 = 4;
pub const DRAFT: i32 = 5;
/// Shown by the window itself, when an address is copied.
#[expect(dead_code, reason = "app.slint sets it, and tests/toasts.rs reads it here")]
pub const ADDRESS_COPIED: i32 = 6;
pub const UNSUBSCRIBED: i32 = 7;
pub const RECEIPT_SENT: i32 = 8;
pub const INTERNAL: i32 = 9;
pub const RESTARTED: i32 = 10;
pub const SCHEDULED: i32 = 11;
pub const NO_ENGINE: i32 = 12;
pub const PICTURE_COPIED: i32 = 13;
/// A mail too long for one picture: it holds the beginning.
pub const PICTURE_CUT: i32 = 14;
/// Proton ended the session of one account, and another took its place.
pub const ACCOUNT_ENDED: i32 = 15;
/// As many accounts as there may be: one has to go before another is added.
pub const ACCOUNTS_FULL: i32 = 16;
/// Linux gives the web engine's pages no sandbox here.
#[cfg_attr(not(target_os = "linux"), expect(dead_code, reason = "tests/toasts.rs reads it, and only Linux shows it"))]
pub const NO_SANDBOX: i32 = 17;

/// What a start has to say, once the mail is on screen: the splash would hide it.
pub fn at_start(app: &crate::App) {
    crate::guard::say_if_restarted(app);
    #[cfg(target_os = "linux")]
    crate::webviews::confined::say_if_missing();
}
