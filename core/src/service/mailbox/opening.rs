//! Opening a message: asked for, decrypted, its PGP/MIME read, cleaned, kept and stored.

use super::super::{
    Arc, Attachment, Deserialize, MIME_CACHE_MESSAGES, MailProtection, Message, MimeAttachment, Result, Service, api,
    body_text, details, html, images::settle_inline, on_worker, parse_mime, safety,
};
use crate::crypto::SignatureStatus;

impl Service {
    pub async fn message(&self, id: &str) -> Result<Arc<Message>> {
        #[derive(Deserialize)]
        struct Reply {
            #[serde(rename = "Message")]
            message: api::ApiMessage,
        }
        if let Some(kept) = self.kept_message(id) {
            return Ok(kept);
        }
        if let Some(stored) = self.stored_message(id).await {
            return Ok(stored);
        }
        let m = self.client.get::<Reply>(&format!("/mail/v4/messages/{id}")).await?.message;
        let senders = self.sender_keys_of(&m.meta.sender.address).await;

        let crypto = self.crypto.clone();
        let (armored, address_id, keys) = (m.body.clone(), m.meta.address_id.clone(), senders.clone());
        let opened = on_worker(move || crypto.decrypt_message(&armored, &address_id, &keys)).await?;

        let mut attachments: Vec<_> = m.attachments.iter().map(api::to_attachment).collect();
        let (body, is_html, signature, inner_subject) =
            self.body_of(id, &m, opened.data, opened.signature, &senders, &mut attachments).await?;
        // As Proton's web client, only a server's subject of "..." stands for one kept inside the encryption.
        let protected_subject = inner_subject.filter(|_| m.meta.subject == "...");

        let (safe_body, protection) = if is_html {
            let (inlined, placed) = self.inline_images(&body, &attachments, id, &m.meta.address_id, &senders).await;
            settle_inline(&mut attachments, &body, &inlined);
            // On a worker: a panic on hostile input then costs this one message, not the app.
            let protected = on_worker(move || Ok(html::protect(&inlined))).await?;
            (placed.fill(&protected.html), protected.protection)
        } else {
            settle_inline(&mut attachments, "", "");
            (String::new(), MailProtection::default())
        };

        let message = Arc::new(Message {
            meta: api::to_meta(&m.meta, None),
            address_id: m.meta.address_id.clone(),
            size: m.size,
            signature,
            details: details::details_of(m.header.as_deref().unwrap_or_default()),
            raw_headers: m.header.clone().unwrap_or_default(),
            unsubscribe: api::to_unsubscribe(m.unsubscribe_methods.as_ref()),
            receipt_requested: api::needs_read_receipt(m.meta.flags, &m.parsed_headers),
            cc: api::cc_of(&m.meta),
            bcc: api::bcc_of(&m.meta),
            reply_to: api::reply_to_of(&m),
            body,
            safe_body,
            protection,
            html: is_html,
            attachments,
            from_proton: Some(m.meta.sender.is_proton == 1),
            official: Some(crate::official::is_official(&m.meta, signature)),
            protected_subject,
        });
        self.keep_message(message.clone());
        self.store_message(&message);
        Ok(message)
    }

    /// The text of a message, whether it is HTML, what its signature says, and the subject its PGP/MIME carries. The
    /// files its PGP/MIME holds join `attachments`.
    async fn body_of(
        &self,
        id: &str,
        m: &api::ApiMessage,
        data: Vec<u8>,
        signature: SignatureStatus,
        senders: &[String],
        attachments: &mut Vec<Attachment>,
    ) -> Result<(String, bool, SignatureStatus, Option<String>)> {
        if !m.mime_type.starts_with("multipart/") {
            return Ok((body_text(&data), m.mime_type == "text/html", signature, None));
        }
        let mut parsed = on_worker(move || Ok(parse_mime(&data))).await?;
        let signature = match parsed.signed.take() {
            // As Proton's web client: the signature of the encrypted message first, then the one in the mail.
            Some(signed) if signature == SignatureStatus::Unsigned => {
                let (crypto, senders) = (self.crypto.clone(), senders.to_vec());
                on_worker(move || Ok(crypto.mime_signature(&signed.data, &signed.signature, &senders))).await?
            }
            _ => signature,
        };
        attachments.extend(parsed.attachments.iter().enumerate().map(|(i, file)| Attachment {
            id: format!("mime-{i}"),
            name: file.name.clone(),
            size: file.data.len() as u64,
            mime: file.mime.clone(),
            key_packets: String::new(),
            signed: false,
            signature: None,
            inline: file.inline,
            content_id: file.content_id.clone(),
            previewable: safety::can_preview(&file.mime),
        }));
        self.remember_mime_files(id, parsed.attachments);
        Ok(match parsed.html {
            Some(html) => (html, true, signature, parsed.subject),
            None => (parsed.text.unwrap_or_default(), false, signature, parsed.subject),
        })
    }

    pub(in crate::service) fn remember_mime_files(&self, id: &str, files: Vec<MimeAttachment>) {
        let mut cache = self.mime_files.lock();
        cache.retain(|(message, _)| message != id);
        if !files.is_empty() {
            cache.push_back((id.to_string(), files));
        }
        while cache.len() > MIME_CACHE_MESSAGES {
            cache.pop_front();
        }
        drop(cache);
    }
}

#[cfg(test)]
mod tests;
