//! Gathers what is to be printed: one message, a thread, or several of either.

use super::{Arc, Deserialize, Error, Message, Result, Service, StreamExt, TryStreamExt, Value, encoded, stream};
use crate::print::{self, Codes, PrintDocument, PrintItem, PrintLabels, PrintOptions};

/// A person printing more than this should export instead, and a mailbox must not be decrypted
/// and laid out by accident.
const MOST_MESSAGES: usize = 100;
const PRINT_CONCURRENCY: usize = 4;
/// `MAILBOX_LABEL_IDS.ALL_MAIL`.
const ALL_MAIL: &str = "5";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PrintScope {
    Message,
    Thread,
    Selected,
    SelectedThreads,
}

impl Service {
    async fn thread_ids(&self, conversations: Vec<String>) -> Result<Vec<String>> {
        let mut ids = Vec::new();
        for conversation in conversations {
            let mut messages = self.thread(&conversation).await?;
            messages.sort_by_key(|message| message.date);
            ids.extend(messages.into_iter().map(|message| message.id));
        }
        Ok(ids)
    }

    async fn print_ids(&self, scope: PrintScope) -> Result<Vec<String>> {
        let (selected, targets) = {
            let view = self.view.lock();
            (view.selected().map(str::to_string), view.targets())
        };
        let conversations = |ids: &[String]| {
            let view = self.view.lock();
            let mut found: Vec<String> =
                ids.iter().filter_map(|id| view.row(id).map(|row| row.conversation_id.clone())).collect();
            found.dedup();
            found
        };
        match scope {
            PrintScope::Message => match selected {
                Some(row) => Ok(vec![self.message_of_row(&row).await?]),
                None => Ok(Vec::new()),
            },
            PrintScope::Selected => Ok(targets),
            PrintScope::Thread => self.thread_ids(conversations(&selected.into_iter().collect::<Vec<_>>())).await,
            PrintScope::SelectedThreads => self.thread_ids(conversations(&targets)).await,
        }
    }

    /// How many messages this sender wrote before a moment. `None` if that could not be learned,
    /// which is not the same as there being none.
    async fn earlier_from(&self, sender: &str, before_seconds: u64) -> Option<u64> {
        let path = format!(
            "/mail/v4/messages?LabelID={ALL_MAIL}&From={}&End={}&Page=0&PageSize=1",
            encoded(sender),
            before_seconds.saturating_sub(1)
        );
        let reply = self.client.get::<Value>(&path).await.ok()?;
        reply.get("Total").and_then(Value::as_u64)
    }

    async fn print_body(&self, message: &Message, images: bool) -> String {
        let urls: Vec<String> = message.protection.images.iter().map(|image| image.url.clone()).collect();
        if images && !urls.is_empty() {
            self.with_remote_images(&message.safe_body, urls).await
        } else {
            message.safe_body.clone()
        }
    }

    /// A build without the `proofs` feature has no codes to print.
    #[cfg(not(feature = "proofs"))]
    #[expect(clippy::unused_self, clippy::unnecessary_wraps, reason = "what it is with the `proofs` feature")]
    fn codes_of(&self, _: &Message, _: &PrintOptions, _: &PrintLabels) -> Result<Codes> {
        Ok(Codes::default())
    }

    pub async fn print_document(
        &self,
        scope: PrintScope,
        options: &PrintOptions,
        labels: &PrintLabels,
    ) -> Result<PrintDocument> {
        let ids = self.print_ids(scope).await?;
        if ids.len() > MOST_MESSAGES {
            return Err(Error::TooManyToPrint { limit: MOST_MESSAGES });
        }
        log::info!("preparing {} messages to print", ids.len());
        let (images, history) = (options.images, options.history);
        let gather = ids.into_iter().map(|id| async move {
            let message = self.message(&id).await?;
            let body = self.print_body(&message, images).await;
            let earlier = if history {
                self.earlier_from(&message.meta.from.email, message.meta.date / 1000).await
            } else {
                None
            };
            let codes = self.codes_of(&message, options, labels)?;
            Ok::<_, Error>((message, body, earlier, codes))
        });
        let gathered: Vec<_> = stream::iter(gather).buffered(PRINT_CONCURRENCY).try_collect().await?;
        let items: Vec<PrintItem<'_>> = gathered
            .iter()
            .map(|(message, body, earlier, codes): &(Arc<Message>, String, Option<u64>, Codes)| PrintItem {
                message,
                body: body.clone(),
                earlier: *earlier,
                codes: codes.clone(),
            })
            .collect();
        Ok(print::document(&items, options, labels))
    }
}

#[cfg(test)]
mod tests;
