//! What a borrower of the session or a check may not do, and what is counted of it: refreshing, changing, and the
//! changes asked so far.

use super::Client;
use crate::request_log::RequestLog;
use std::sync::{Arc, atomic::Ordering};

impl Client {
    /// For a process borrowing the app's session. A refresh rotates the tokens on the server, which
    /// would sign the app out, so an expired token simply ends the borrower's work.
    pub fn forbid_refresh(&self) {
        self.refresh_forbidden.store(true, Ordering::Relaxed);
    }

    /// For a check that must change nothing of the account, whatever is clicked: every request but a read is refused.
    pub fn forbid_changes(&self) {
        self.changes_forbidden.store(true, Ordering::Relaxed);
    }

    pub fn changes_forbidden(&self) -> bool {
        self.changes_forbidden.load(Ordering::Relaxed)
    }

    /// How many changes have been asked of Proton since the start, refused ones included.
    #[must_use]
    pub fn changes_asked(&self) -> u64 {
        self.changes_asked.load(Ordering::Relaxed)
    }

    /// Keeps a record of every request from now on, for a check to summarize.
    pub fn record_requests(&self) -> Arc<RequestLog> {
        self.requests.get_or_init(|| Arc::new(RequestLog::new())).clone()
    }
}
