//! What a row of the view opens: itself when it is a message, and one of its messages when it is a conversation,
//! which only the view can tell while the row is in it.

use super::{Arc, Error, Message, Result, Service, api};
use crate::model::MessageMeta;

/// A row as the view held it when asked: whether it was there at all, and the folder it was shown in when it is a
/// conversation's, which chooses its message.
#[derive(Debug, PartialEq, Eq)]
pub struct RowOpens {
    pub(super) id: String,
    pub(super) conversation_in: Option<String>,
    pub(super) in_view: bool,
}

impl RowOpens {
    /// A row the view did not hold is no row to read ahead: what it is cannot be told.
    #[must_use]
    pub const fn in_view(&self) -> bool {
        self.in_view
    }
}

impl Service {
    /// The message a row opens. Only a conversation has to ask, and it asks once.
    pub async fn message_of_row(&self, id: &str) -> Result<String> {
        let row = self.row_opens(id);
        self.message_of(row).await
    }

    /// What a row opens, settled while the row is in the view. Read later, after the person went to another folder,
    /// a conversation's row was taken for a message, and its id was asked for as one, which Proton refuses.
    pub fn row_opens(&self, id: &str) -> RowOpens {
        let (in_view, conversation_in) = {
            let view = self.view.lock();
            // A row of the folder just left, still on screen: a message's id is never a conversation's.
            view.row(id).map_or_else(
                || (false, view.shelved_conversation(id)),
                |row| (true, (row.messages > 0).then(|| view.folder.clone())),
            )
        };
        RowOpens { id: id.to_string(), conversation_in, in_view }
    }

    /// The message a row settled by `row_opens` opens. A row the view did not hold is taken for a message, as a mail
    /// chosen inside a conversation is.
    pub async fn message_of(&self, row: RowOpens) -> Result<String> {
        let Some(folder) = row.conversation_in else { return Ok(row.id) };
        let thread = self.thread(&row.id).await?;
        api::message_to_open(&thread, &folder).ok_or_else(|| Error::other("An empty conversation"))
    }

    /// The message at what `message_of` answered. A conversation that could not be read has no message to open: its own
    /// id, asked for as a message's, is refused by Proton, and on a broken connection every mail opened was asked so.
    pub async fn message_at(&self, target: Result<String>) -> Result<Arc<Message>> {
        self.message(&target?).await
    }

    pub fn is_conversation_row(&self, id: &str) -> bool {
        self.view.lock().row(id).is_some_and(|row| row.messages > 0)
    }

    pub fn has_row(&self, id: &str) -> bool {
        self.view.lock().row(id).is_some()
    }

    /// Whether a logo may stand for the sender of a mail opened from the row `id`. One kept on disk from before the
    /// server's mark was read has none, while its row, listed since, does.
    pub fn may_have_logo(&self, mail: &MessageMeta, id: &str) -> bool {
        let same = |row: &MessageMeta| row.from.email.eq_ignore_ascii_case(&mail.from.email);
        mail.sender_picture || self.view.lock().row(id).is_some_and(|row| row.sender_picture && same(row))
    }
}
