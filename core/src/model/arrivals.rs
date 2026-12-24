//! Mail that came since the last look, for the notification of it.

use serde::Serialize;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct NewMail {
    pub count: u64,
    /// When Proton was asked the time before, in seconds since 1970: what is new came after it.
    pub since: u64,
}

/// What a notification names of a letter: its text never leaves the window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Arrived {
    pub sender: String,
    pub subject: String,
}
