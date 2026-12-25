//! Gathers what is to be printed: one message, a thread, or several of either.

use super::{Arc, Deserialize, Error, Message, Result, Service, StreamExt, TryStreamExt, Value, encoded, stream};
use crate::{
    print::{self, Codes, PrintDocument, PrintItem, PrintLabels, PrintOptions},
    text::escape,
};

/// A person printing more than this should export instead, and a mailbox must not be decrypted
/// and laid out by accident.
const MOST_MESSAGES: usize = 100;
const PRINT_CONCURRENCY: usize = 4;
/// `MAILBOX_LABEL_IDS.ALL_MAIL`.
const ALL_MAIL: &str = "5";
const LINES_KEPT: &str = "white-space:pre-wrap;overflow-wrap:anywhere";

/// What to print. A mail is named by whoever shows it: which one is open in a conversation, its row does not say.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PrintScope {
    /// The message of this id.
    Message(String),
    /// Every message of the conversation of this id.
    Thread(String),
    Selected,
    SelectedThreads,
}

const fn too_many(messages: usize) -> Result<()> {
    if messages > MOST_MESSAGES { Err(Error::TooManyToPrint { limit: MOST_MESSAGES }) } else { Ok(()) }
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
        let targets = self.view.lock().targets();
        match scope {
            PrintScope::Message(id) => Ok(vec![id]),
            PrintScope::Thread(conversation) => self.thread_ids(vec![conversation]).await,
            PrintScope::Selected => {
                // Settled before the first question: the person may leave the folder meanwhile.
                let rows: Vec<_> = targets.iter().map(|id| self.row_opens(id)).collect();
                let mut ids = Vec::with_capacity(rows.len());
                for row in rows {
                    ids.push(self.message_of(row).await?);
                }
                Ok(ids)
            }
            PrintScope::SelectedThreads => {
                let mut conversations: Vec<String> = {
                    let view = self.view.lock();
                    targets.iter().filter_map(|id| view.row(id).map(|row| row.conversation_id.clone())).collect()
                };
                conversations.dedup();
                self.thread_ids(conversations).await
            }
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
        // A mail of plain text has no HTML: its own text is what is shown. The picture of a mail does not take the
        // printout's styles, so what keeps its lines stands with it.
        if !message.html {
            return format!(r#"<div style="{LINES_KEPT}">{}</div>"#, escape(&message.body));
        }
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
        too_many(ids.len())?;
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
