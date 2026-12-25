//! The inbox by category: whether the account has its categories on, which it shows, and the counts of each tab.

use super::{Error, Method, Result, Service, Value, api, json};
use crate::{
    categories::{self, Categories},
    view::Filters,
};

const ORGANIZATION_SETTINGS: &str = "/core/v4/organizations/settings";
/// Labels by their ids. Proton's own client finds the categories among the system folders, `labels?Type=4`, but to this
/// one that list comes without them, on an account whose categories are on.
const LABELS_BY_ID: &str = "/core/v4/labels/by-ids";

/// How often an answer that did not arrive is asked for again, once a mail check each.
const TRIES: u8 = 5;

/// The answers about categories that did not arrive. A refusal is an answer: asking again would change nothing.
#[derive(Default)]
pub(super) struct Missed {
    pub settings: bool,
    pub labels: bool,
    /// Whether the account may have an organization, as its opening has just heard: for the first reading alone.
    pub organization: Option<bool>,
    tries: u8,
}

impl Service {
    async fn category_labels(&self) -> Result<Value> {
        let ids = categories::ALL.map(|(id, _)| id);
        self.client.post(LABELS_BY_ID, json!({ "LabelIDs": ids })).await
    }

    /// Whether the organization lets its people use categories. Without one it does, as Proton's client has a free
    /// account's stand-in organization say; with one it says so itself, and a failure is a no.
    async fn categories_allowed(&self) -> Result<bool> {
        let heard = self.categories_missed.lock().organization.take();
        let may_have_one = match heard {
            Some(answer) => answer,
            None => api::may_have_organization(&self.user().await?),
        };
        if !may_have_one {
            return Ok(true);
        }
        match self.client.get::<Value>(ORGANIZATION_SETTINGS).await {
            Ok(settings) => Ok(categories::allowed_by(&settings)),
            Err(error) if error.link().is_some() => Err(error),
            Err(_) => Ok(false),
        }
    }

    /// When the mailbox opens, beside the mail settings, and again after a setting of theirs changed. Whatever fails
    /// leaves the inbox whole, as it was before categories.
    pub async fn read_categories(&self) {
        let (allowed, labels) = futures::join!(self.categories_allowed(), self.category_labels());
        let did_not_arrive = |error: &Error| error.link().is_some();
        self.categories_missed.lock().labels =
            allowed.as_ref().is_err_and(did_not_arrive) || labels.as_ref().is_err_and(did_not_arrive);
        let list = labels.map(|labels| categories::from_labels(&labels));
        if let Err(error) = &list {
            log::warn!("no categories: {}", error.kind());
        }
        let mut kept = self.categories.write();
        kept.allowed = allowed.unwrap_or(false);
        kept.list = list.unwrap_or_default();
        let (on, shown, all) = (kept.on(), kept.tabs().len(), kept.list.len());
        drop(kept);
        log::info!("categories: {on}, {shown} of {all} shown");
    }

    /// Asks again for what did not arrive when the mailbox opened, after a mail check that Proton answered. An inbox
    /// shown whole for want of it turns to Primary, unless it is being searched or filtered. Says whether the tabs
    /// came.
    pub async fn read_missed_categories(&self) -> bool {
        let settings = {
            let mut missed = self.categories_missed.lock();
            if !(missed.settings || missed.labels) || missed.tries >= TRIES {
                return false;
            }
            missed.tries += 1;
            missed.settings
        };
        let before = self.categories.read().on();
        if settings {
            self.read_habits().await;
        }
        self.read_categories().await;
        let came = !before && self.categories.read().on();
        let whole_inbox = {
            let view = self.view.lock();
            view.folder == super::view::INBOX && view.category().is_none() && *view.filters() == Filters::default()
        };
        if came && whole_inbox {
            self.view_open(super::view::INBOX).await;
        }
        came
    }

    /// The person's own setting, as Proton's settings change it.
    pub async fn set_categories_on(&self, on: bool) -> Result<()> {
        let body = json!({"MailCategoryView": on});
        self.client.act_with(Method::PUT, "/mail/v4/settings/mail-category-view", body).await?;
        self.categories.write().chosen = on;
        Ok(())
    }

    /// A category's tab shown or hidden, as Proton's settings do it (`updateLabel`): the label goes back with its name,
    /// colour and notifications as Proton has them now, and `Display` changed. Primary keeps its tab.
    pub async fn show_category(&self, id: &str, shown: bool) -> Result<()> {
        if id == categories::PRIMARY || categories::name_of(id).is_none() {
            return Err(Error::other("Only a category besides Primary can be hidden"));
        }
        let reply = self.category_labels().await?;
        let label = categories::label_in(&reply, id).ok_or_else(|| Error::other("The account has no such category"))?;
        let body = categories::shown_change(label, shown);
        self.client.act_with(Method::PUT, &format!("/core/v4/labels/{id}"), body).await?;
        if let Some(category) = self.categories.write().list.iter_mut().find(|category| category.id == id) {
            category.shown = shown;
        }
        Ok(())
    }

    /// The categories as last read.
    pub fn categories(&self) -> Categories {
        self.categories.read().clone()
    }
}

#[cfg(test)]
mod tests;
