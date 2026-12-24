//! How much mail each folder holds, and whether some came since the last look.

use super::{super::now_seconds, Deserialize, Result, Service, api};
use crate::model::{Counts, MailChange, NewMail};

/// How much mail each folder held, and when Proton was asked.
#[derive(Clone)]
pub struct Counted {
    pub counts: Counts,
    /// Seconds since 1970.
    pub at: u64,
}

/// What came to the inbox after `before`: nothing at the first look, when there is nothing to compare with.
pub fn new_since(before: Option<&Counted>, after: &Counts) -> NewMail {
    before.map_or_else(NewMail::default, |before| NewMail {
        count: api::new_mail_count(&before.counts, after),
        since: before.at,
    })
}

impl Service {
    pub async fn counts(&self) -> Result<Counts> {
        let counted = self.asked_counts().await?;
        *self.last_counts.lock() = Some(counted.clone());
        Ok(counted.counts)
    }

    pub(in crate::service) async fn asked_counts(&self) -> Result<Counted> {
        #[derive(Deserialize)]
        #[serde(rename_all = "PascalCase")]
        struct Reply {
            counts: Vec<api::ApiCount>,
        }
        let path = if self.groups_mail() { "/mail/v4/conversations/count" } else { "/mail/v4/messages/count" };
        // Where categories may be used, Proton is told whether to count them in the inbox only, as its client does.
        let only_inbox = self.categories.read().count_parameter();
        let path =
            only_inbox.map_or_else(|| path.to_string(), |only| format!("{path}?OnlyInInboxForCategories={only}"));
        // Taken before the question: what comes while it is answered counts as new the next time.
        let at = now_seconds();
        let reply: Reply = self.client.get(&path).await?;
        Ok(Counted { counts: api::to_counts(&reply.counts), at })
    }

    /// What arrived since the last look; nothing when nothing changed.
    pub async fn check_mail(&self) -> Result<Option<MailChange>> {
        let before = self.last_counts.lock().clone();
        let after = self.counts().await?;
        if before.as_ref().is_some_and(|before| before.counts == after) {
            return Ok(None);
        }
        self.threads.lock().clear();
        self.lists_read.lock().forget();
        Ok(Some(MailChange {
            new_mail: new_since(before.as_ref(), &after),
            unread: after.get("inbox").map_or(0, |c| c.unread),
            counts: after,
        }))
    }
}
