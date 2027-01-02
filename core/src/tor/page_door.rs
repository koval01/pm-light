//! The door for Proton's page in a webview, which cannot give a password: open only while the page is.

use super::{
    Tor,
    socks::{self, Entry, Purpose},
};
use crate::error::Result;
use std::{net::SocketAddr, sync::Weak};
use tokio::task::JoinHandle;

/// Open for as long as this is kept. Dropping it closes the door and ends every connection that came in by it, so no
/// way out of a screen, an error's included, can leave it open.
pub struct PageDoor {
    address: SocketAddr,
    serving: JoinHandle<()>,
}

impl PageDoor {
    pub(super) fn open(tor: Weak<Tor>) -> Result<Self> {
        let (address, accepting) = socks::listen_now()?;
        let serving = tokio::spawn(socks::serve(accepting, tor, Entry::Open(Purpose::Page)));
        log::info!("a door for a page opened");
        Ok(Self { address, serving })
    }

    #[must_use]
    pub const fn address(&self) -> SocketAddr {
        self.address
    }
}

impl Drop for PageDoor {
    fn drop(&mut self) {
        self.serving.abort();
        log::info!("the door for a page closed");
    }
}

#[cfg(test)]
mod tests;
