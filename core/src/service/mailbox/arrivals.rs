//! Who wrote the mail that has just come and under what subject, for the notification of it. Proton can read both, so no
//! key is needed, and an account beside the one on screen can be asked as well.

use super::{Deserialize, ListOptions, Result, Service, api, safety};
use crate::model::{Arrived, NewMail};

/// More at once are told of by their number, as Proton's client does on Windows.
const MOST: u64 = 3;
/// This computer's clock and Proton's differ a little.
const CLOCKS_APART: u64 = 60;
const SENDER_CHARS: usize = 80;
const SUBJECT_CHARS: usize = 160;

impl Service {
    /// The mail `new` counts, the oldest first. Nothing when it cannot be told which that is: there is too much of it, or
    /// the count grew because older mail was marked unread somewhere else.
    pub async fn arrivals(&self, new: NewMail) -> Result<Vec<Arrived>> {
        #[derive(Deserialize)]
        #[serde(rename_all = "PascalCase")]
        struct Reply {
            messages: Vec<api::ApiMessageMeta>,
        }
        if !(1..=MOST).contains(&new.count) {
            return Ok(Vec::new());
        }
        let options = ListOptions { limit: Some(new.count), unread: Some(true), ..ListOptions::default() };
        let reply: Reply =
            self.client.get(&format!("/mail/v4/messages?{}", api::list_query("inbox", &options))).await?;
        // Locked or signed out meanwhile: nothing of the account is shown any more.
        if self.client.session().is_none() {
            return Ok(Vec::new());
        }
        let is_new = |m: &&api::ApiMessageMeta| m.unread == 1 && m.time.saturating_add(CLOCKS_APART) >= new.since;
        let arrived: Vec<Arrived> = reply.messages.iter().rev().filter(is_new).map(named).collect();
        let all_told = u64::try_from(arrived.len()).is_ok_and(|found| found == new.count);
        Ok(if all_told { arrived } else { Vec::new() })
    }
}

fn named(m: &api::ApiMessageMeta) -> Arrived {
    let name = safety::shown_line(m.sender.name.as_deref().unwrap_or_default(), SENDER_CHARS);
    let sender = if name.is_empty() { safety::shown_line(&m.sender.address, SENDER_CHARS) } else { name };
    Arrived { sender, subject: safety::shown_line(&m.subject, SUBJECT_CHARS) }
}

#[cfg(test)]
mod tests;
