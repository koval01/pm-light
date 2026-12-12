//! A mail's files, checked against the signature their sender made over each.
//!
//! Anyone who has a person's public key, which is everyone, can encrypt a file to them: that it opens says nothing of
//! who made it. Only the signature does.

use super::{Attachment, Message, Result, Service, on_worker};
use crate::crypto::SignatureStatus;

impl Service {
    /// The file, and what its signature says of it.
    pub async fn checked_attachment(&self, message: &Message, file: &Attachment) -> Result<(Vec<u8>, SignatureStatus)> {
        let data = self.open_attachment(&message.meta.id, file, &message.address_id).await?;
        // A file inside the mail's own body is under the signature of the mail.
        if file.id.starts_with("mime-") {
            return Ok((data, message.signature));
        }
        let senders =
            if file.signature.is_some() { self.sender_keys_of(&message.meta.from.email).await } else { vec![] };
        let signature = self.signature_of(file, &data, &senders).await;
        if signature == SignatureStatus::Invalid {
            log::warn!("a file's signature does not fit it");
        }
        Ok((data, signature))
    }

    /// What a file with no signature is called here is for the caller to judge: forwarded files have none.
    pub(super) async fn signature_of(&self, file: &Attachment, data: &[u8], senders: &[String]) -> SignatureStatus {
        let Some(signature) = file.signature.clone() else { return SignatureStatus::Unsigned };
        let (crypto, data, senders) = (self.crypto.clone(), data.to_vec(), senders.to_vec());
        // What cannot be checked is not known to be good: a panic on a hostile signature counts as one that fails.
        on_worker(move || Ok(crypto.file_signature(&data, &signature, &senders)))
            .await
            .unwrap_or(SignatureStatus::Invalid)
    }
}

#[cfg(test)]
mod tests;
