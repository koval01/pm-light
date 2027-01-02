//! The circuits of each purpose, and giving them up: what ran over them is cut, and what was being built over them is
//! built again.

use super::socks::Purpose;
use crate::error::{Error, Result};
use arti_client::TorClient;
use parking_lot::RwLock;
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::sync::watch;
use tor_rtcompat::PreferredRuntime;

type Client = Arc<TorClient<PreferredRuntime>>;

/// The circuits of one purpose.
struct Own {
    client: RwLock<Client>,
    /// Counts the times they were given up, so that a connection kept alive cannot carry on over one of them.
    cuts: watch::Sender<u64>,
}

impl Own {
    fn new(base: &Client) -> Self {
        Self { client: RwLock::new(base.isolated_client()), cuts: watch::Sender::new(0) }
    }
}

/// One Tor client for each purpose: they share the guards and the directory, and never a circuit.
pub(super) struct Circuits {
    base: Client,
    proton: Own,
    quad9: Own,
    page: Own,
}

impl Circuits {
    pub(super) fn new(base: Client) -> Self {
        Self { proton: Own::new(&base), quad9: Own::new(&base), page: Own::new(&base), base }
    }

    pub(super) const fn base(&self) -> &Client {
        &self.base
    }

    const fn of(&self, purpose: Purpose) -> &Own {
        match purpose {
            Purpose::Proton => &self.proton,
            Purpose::Quad9 => &self.quad9,
            Purpose::Page => &self.page,
        }
    }

    pub(super) fn client(&self, purpose: Purpose) -> Client {
        self.of(purpose).client.read().clone()
    }

    /// Tells when the circuits of `purpose` are given up, from now on.
    pub(super) fn follow(&self, purpose: Purpose) -> watch::Receiver<u64> {
        self.of(purpose).cuts.subscribe()
    }

    /// How many times the circuits of `purpose` were given up.
    pub(super) fn given_up(&self, purpose: Purpose) -> u64 {
        *self.of(purpose).cuts.borrow()
    }

    /// New circuits for `purpose` from now on, and what is open over the old ones cut. The new ones are in place before
    /// the cut is told, so whoever hears of it finds them.
    pub(super) fn give_up(&self, purpose: Purpose) {
        let own = self.of(purpose);
        *own.client.write() = self.base.isolated_client();
        own.cuts.send_modify(|cuts| *cuts = cuts.wrapping_add(1));
    }
}

/// What `build` makes, over circuits that were not given up while it was being made: then it is dropped and built
/// again, for at most `limit` in all. `build` is given the time left, and takes its circuits anew each time.
/// A cut that comes after is left in `cut` for whoever uses what was built.
pub(super) async fn uncut<T, F>(
    limit: Duration,
    cut: &mut watch::Receiver<u64>,
    mut build: impl FnMut(Duration) -> F,
) -> Result<T>
where
    F: Future<Output = Result<T>>,
{
    let deadline = Instant::now() + limit;
    loop {
        cut.mark_unchanged();
        tokio::select! {
            biased;
            told = cut.changed() => {
                told.map_err(|_| Error::Network("Tor is gone".to_string()))?;
            }
            built = build(deadline.saturating_duration_since(Instant::now())) => {
                // The cut may come as the building ends, after it was last asked about.
                if !cut.has_changed().unwrap_or(false) {
                    return built;
                }
            }
        }
        log::info!("Tor: circuits given up while a stream was built over them: it is built again");
    }
}

#[cfg(test)]
mod tests;
