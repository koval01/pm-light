//! How a letter begins: the text of a new one, an answer or a draft opened again, and the signature it carries.

use super::{ComposeLabels, ComposeMode, ComposeState, Message, OwnAddress, Result, Service, compose};

impl Service {
    pub async fn compose(
        &self,
        mode: ComposeMode,
        message_id: Option<&str>,
        labels: &ComposeLabels,
    ) -> Result<ComposeState> {
        let message = match message_id {
            Some(id) => {
                let opened = self.opened.lock().iter().find(|m| m.meta.id == id).cloned();
                Some(match opened {
                    Some(message) => message,
                    None => self.message(id).await?,
                })
            }
            None => None,
        };
        let starts_fresh = !matches!(mode, ComposeMode::Draft);
        let own = self.signing_addresses(&labels.proton_footer);
        let mut state = compose::compose_from(mode, message.as_deref(), &own, labels);
        if self.is_plain_letter(mode, message.as_deref()) {
            return Ok(compose::plain::into_plain(state, mode, message.as_deref(), &own, labels));
        }
        if starts_fresh {
            state.body = compose::styled_first_line(&state.body, &self.habits());
        }
        Ok(state)
    }

    /// A new letter is as the account asks, and any other is of the type of the mail it starts from.
    fn is_plain_letter(&self, mode: ComposeMode, message: Option<&Message>) -> bool {
        let starts_from = message.filter(|_| mode != ComposeMode::New);
        starts_from.map_or_else(|| self.habits().plain_drafts, |m| !m.html)
    }

    /// Whether a letter that starts from nothing is written as text.
    pub fn new_letters_are_plain(&self) -> bool {
        self.is_plain_letter(ComposeMode::New, None)
    }

    /// Each address's signature as a letter carries it, with Proton's line when the account has it.
    pub(super) fn signing_addresses(&self, footer: &str) -> Vec<OwnAddress> {
        let mut own = self.addresses();
        if self.habits().proton_footer && !footer.is_empty() {
            for address in &mut own {
                address.signature = compose::with_footer(&address.signature, footer);
            }
        }
        own
    }

    /// The body with the signature of the address now sending it.
    pub fn switch_signature(&self, body: &str, email: &str, footer: &str) -> String {
        compose::replace_signature(body, compose::signature_for(&self.signing_addresses(footer), Some(email)))
    }

    /// The same for a letter written as text, which has to name the signature it replaces.
    pub fn switch_plain_signature(&self, body: &str, from: Option<&str>, email: &str, footer: &str) -> String {
        let own = self.signing_addresses(footer);
        compose::plain::replace_signature(
            body,
            compose::signature_for(&own, from),
            compose::signature_for(&own, Some(email)),
        )
    }
}
