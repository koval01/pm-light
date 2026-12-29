//! Everything behind the interface: the network, sign-in, keys and mail. It knows nothing about
//! windows, so all of it can be tested without one.
#![cfg_attr(not(test), forbid(unsafe_code))]
// Proving that a future may move between threads walks its whole nesting, and the deepest of ours (a printout of mail,
// reading a list again after a change) go past the default of 128: nightly warns that this will not compile one day
// (rust-lang/rust#159228). 144 was enough; the nightly jobs in sanitizers.yml refuse any such warning.
#![recursion_limit = "256"]

pub mod accounts;
pub mod calendar;
pub mod categories;
pub mod client;
pub mod compose;
pub mod crypto;
pub mod details;
pub mod dns;
pub mod domain_check;
pub mod eml;
pub mod error;
pub mod failure;
pub mod file_kind;
#[cfg(feature = "fuzzing")]
pub mod fuzzing;
pub mod html;
pub mod image_metadata;
pub mod import;
pub mod journal;
pub mod keymap;
pub mod mail_store;
pub mod mailto;
pub mod mapping;
pub mod mime;
pub mod model;
pub mod official;
pub mod page;
mod pattern;
pub mod print;
mod probe;
#[cfg(feature = "proofs")]
pub mod proofs;
pub mod ranking;
pub mod request_log;
pub mod safety;
pub mod search;
pub mod send;
pub mod service;
pub mod sieve;
#[cfg(test)]
mod test_server;
pub mod text;
pub mod timing;
pub mod tls;
pub mod tor;
pub mod transparency;
pub mod vault;
pub mod vcard;
pub mod view;

pub use client::{Client, Ending, PROTON_API, Session};

/// Where the code lives, and where a build's commit can be read.
pub const REPOSITORY: &str = "https://github.com/koval01/pm-light";
/// The most a Windows credential holds, `CRED_MAX_CREDENTIAL_BLOB_SIZE`. Text goes there as UTF-16,
/// so a saved session must stay under half as many characters.
pub const WINDOWS_CREDENTIAL_BYTES: usize = 2560;

/// Bytes as lowercase hexadecimal, two digits each.
#[must_use]
pub fn hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .flat_map(|byte| [byte >> 4, byte & 0x0f])
        .filter_map(|digit| char::from_digit(u32::from(digit), 16))
        .collect()
}
pub use error::{Error, Link, Result};
pub use service::{AuthStep, PrintScope, Service, SessionStore};
