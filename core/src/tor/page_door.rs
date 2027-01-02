//! The door for Proton's page in a webview: open only while the page is, and only to who knows its password.

use super::{
    Tor, connect, random_word,
    socks::{self, Purpose},
};
use crate::error::{Error, Result};
use std::{net::SocketAddr, sync::Weak};
use tokio::task::JoinHandle;

/// Where a door is, and what it asks for.
#[derive(Clone)]
pub struct PageWay {
    pub address: SocketAddr,
    pub name: String,
    pub password: String,
}

/// Open for as long as this is kept. Dropping it closes the door and ends every connection that came in by it, so no
/// way out of a screen, an error's included, can leave it open.
pub struct PageDoor {
    way: PageWay,
    serving: JoinHandle<()>,
}

impl PageDoor {
    /// Each door has a name and a password of its own.
    pub(super) fn open(tor: Weak<Tor>) -> Result<Self> {
        let (address, accepting) = socks::listen_now()?;
        let way = PageWay { address, name: random_word(), password: random_word() };
        let known = connect::credentials(&way.name, &way.password);
        let serving = tokio::spawn(socks::serve_each(accepting, move |stream| {
            let (tor, known) = (tor.clone(), known.clone());
            async move {
                connect::handle(stream, &known, |host, port| {
                    let tor = tor.upgrade();
                    async move {
                        let tor = tor.ok_or_else(|| Error::Network("Tor has stopped".to_string()))?;
                        tor.connect(Purpose::Page, &host, port).await
                    }
                })
                .await
            }
        }));
        log::info!("a door for a page opened");
        Ok(Self { way, serving })
    }

    #[must_use]
    pub fn way(&self) -> PageWay {
        self.way.clone()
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
