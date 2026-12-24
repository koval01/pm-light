//! Conversations as Proton lists them, and as rows of a folder.

use super::{ApiAddr, STARRED, addresses, label_of};
use crate::model::{Address, MessageMeta};
use serde::Deserialize;

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct ApiConversationLabel {
    #[serde(rename = "ID")]
    pub id: String,
    pub context_time: u64,
    pub context_num_unread: u32,
    pub context_num_attachments: u64,
    /// The same for the messages of the conversation in this folder.
    pub context_expiration_time: u64,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub struct ApiConversation {
    #[serde(rename = "ID")]
    pub id: String,
    pub subject: String,
    pub senders: Vec<ApiAddr>,
    pub recipients: Vec<ApiAddr>,
    pub time: u64,
    pub num_messages: u32,
    pub num_unread: u32,
    pub num_attachments: u64,
    pub labels: Vec<ApiConversationLabel>,
}

/// Everyone who wrote in it, under the address of the first, which is what a logo is found by.
fn senders_of(c: &ApiConversation) -> Address {
    let Some(first) = c.senders.first() else { return Address { name: None, email: String::new() } };
    let mut names: Vec<&str> = Vec::new();
    for sender in &c.senders {
        let name = sender.name.as_deref().filter(|name| !name.is_empty()).unwrap_or(&sender.address);
        if !names.contains(&name) {
            names.push(name);
        }
    }
    if names.len() < 2 { first.into() } else { Address { name: Some(names.join(", ")), email: first.address.clone() } }
}

/// A conversation as a row of a folder: what counts is what it holds in that folder, and it goes
/// by the time of the newest mail there. The conversation's own id stands where a message's would.
#[must_use]
pub fn conversation_row(c: &ApiConversation, folder: &str) -> MessageMeta {
    let label = label_of(folder);
    let here = c.labels.iter().find(|known| known.id == label);
    let context = |value: fn(&ApiConversationLabel) -> u64| here.map_or(0, value);
    let time = Some(context(|here| here.context_time)).filter(|time| *time > 0).unwrap_or(c.time);
    let unread = here.map_or(c.num_unread > 0, |here| here.context_num_unread > 0);
    let files = Some(context(|here| here.context_num_attachments)).filter(|files| *files > 0);
    MessageMeta {
        id: c.id.clone(),
        folder: folder.to_string(),
        from: senders_of(c),
        to: addresses(&c.recipients),
        subject: c.subject.clone(),
        snippet: String::new(),
        date: time * 1000,
        unread,
        starred: c.labels.iter().any(|known| known.id == STARRED),
        labels: c.labels.iter().map(|known| known.id.clone()).collect(),
        attachment_count: files.unwrap_or(c.num_attachments),
        conversation_id: c.id.clone(),
        messages: c.num_messages.max(1),
        expires: here.map_or(0, |here| here.context_expiration_time),
        sender_picture: c.senders.first().is_some_and(ApiAddr::has_picture),
    }
}
