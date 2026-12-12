//! Whether a mail may be marked as Proton's own.
//!
//! Anyone can write Proton's name and address into a mail, so nothing in the mail is believed. Proton's server says of
//! each sender whether it was Proton itself (`Sender.IsProton`), over a connection only Proton's keys open, and
//! Proton's client marks by that word alone. Here it is needed and not enough: whatever speaks against the mail takes
//! the mark away, as a mark missing from a real mail does no harm, and one on a forged mail does.

use crate::{crypto::SignatureStatus, dns, mapping::ApiMessageMeta};

/// `MESSAGE_FLAGS.FLAG_RECEIVED`.
const RECEIVED: u64 = 1;
/// What speaks against a mail, of Proton's `MESSAGE_FLAGS`.
const DOUBTS: [u64; 6] = [
    1 << 9,  // FLAG_IMPORTED: put into the mailbox by its owner, from anywhere
    1 << 22, // FLAG_SYNCED: copied from Gmail
    1 << 26, // FLAG_DMARC_FAIL: not sent by who its address names
    1 << 30, // FLAG_PHISHING_AUTO
    1 << 33, // FLAG_SUSPICIOUS
    1 << 35, // FLAG_AUTO_FORWARDEE: passed on by someone else
];
const SPAM: &str = "4";

/// Proton's word, an address at one of Proton's domains, and nothing that speaks against it.
#[must_use]
pub fn is_official(mail: &ApiMessageMeta, signature: SignatureStatus) -> bool {
    mail.sender.is_proton == 1
        && at_protons_domain(&mail.sender.address)
        && mail.flags & RECEIVED != 0
        && DOUBTS.iter().all(|doubt| mail.flags & doubt == 0)
        && !mail.label_ids.iter().any(|label| label == SPAM)
        && signature != SignatureStatus::Invalid
}

/// A plain address only: one `@`, and nothing in it that could be read as another address.
fn at_protons_domain(address: &str) -> bool {
    let plain = address.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"@.-_+".contains(&byte));
    let Some((name, domain)) = address.split_once('@') else { return false };
    plain && !name.is_empty() && !domain.contains('@') && !domain.ends_with('.') && dns::is_protons(domain)
}

#[cfg(test)]
mod tests;
