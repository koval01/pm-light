//! How much mail each folder holds, and whether some came since the last look.

use super::{Deserialize, Result, Service, api};
use crate::model::{Counts, MailChange};

impl Service {
    pub async fn counts(&self) -> Result<Counts> {
        let counts = self.asked_counts().await?;
        *self.last_counts.lock() = Some(counts.clone());
        Ok(counts)
    }

    pub(in crate::service) async fn asked_counts(&self) -> Result<Counts> {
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
        let reply: Reply = self.client.get(&path).await?;
        Ok(api::to_counts(&reply.counts))
    }

    /// What arrived since the last look; nothing when nothing changed.
    pub async fn check_mail(&self) -> Result<Option<MailChange>> {
        let before = self.last_counts.lock().clone();
        let after = self.counts().await?;
        if before.as_ref() == Some(&after) {
            return Ok(None);
        }
        self.threads.lock().clear();
        self.lists_read.lock().forget();
        Ok(Some(MailChange {
            new_mail: before.as_ref().map_or(0, |b| api::new_mail_count(b, &after)),
            unread: after.get("inbox").map_or(0, |c| c.unread),
            counts: after,
        }))
    }
}
