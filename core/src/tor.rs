//! Tor, inside the program, by the Tor Project's own Rust implementation (arti).
//!
//! When the person chooses Tor, nothing of the app's goes to the network another way: Proton's API, Quad9 and Proton's
//! verification page all pass through a SOCKS5 door that only this program opens, on the loopback interface, to
//! Proton's and Quad9's hosts alone. If Tor cannot connect, the app waits and says so; it never falls back to a direct
//! connection, which would show the very address Tor was chosen to hide.
//!
//! Proton's onion site is the default route: the connection never leaves Tor, and no exit relay sees it. The other
//! route leaves Tor at an exit for `mail-api.proton.me`, where Proton's pinned keys still guard the session.
//!
//! What Tor keeps on disk, the guards above all, stays between starts: choosing new guards each time is what would
//! make a person easier to follow.

mod circuits;
mod connections;
mod hops;
mod page_door;
pub mod slow;
mod socks;

pub use connections::Connections;
pub use hops::Hop;
pub use page_door::PageDoor;

use circuits::{Circuits, uncut};
use hops::hops_of;
use socks::{Entry, Purpose};

/// For the fuzzer (fuzz/): what a program on this machine sends to the door, read as the door reads it, with or
/// without passwords asked for.
#[cfg(feature = "fuzzing")]
pub(crate) fn door_for_fuzzing(bytes: &[u8], with_passwords: bool) {
    use tokio::io::AsyncWriteExt;
    let entry = if with_passwords {
        Entry::Passwords(vec![("p".to_string(), "word".to_string(), Purpose::Proton)])
    } else {
        Entry::Open(Purpose::Page)
    };
    let Ok(runtime) = tokio::runtime::Builder::new_current_thread().enable_time().build() else { return };
    runtime.block_on(async {
        let (mut client, mut door) = tokio::io::duplex(64 * 1024);
        if client.write_all(bytes).await.is_err() || client.shutdown().await.is_err() {
            return;
        }
        let read = tokio::time::timeout(std::time::Duration::from_secs(1), socks::handshake(&mut door, &entry)).await;
        if let Ok(Ok(Some(asked))) = read {
            let _ = socks::may_go(asked.purpose, &asked.target, asked.port);
        }
    });
}

#[cfg(test)]
mod tests;

use crate::error::{Error, Result};
use arti_client::{HasKind, TorClient, TorClientConfig, config::CfgPath};
use futures::StreamExt;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::{
    net::SocketAddr,
    path::Path,
    sync::{Arc, Once},
    time::{Duration, Instant},
};
use tokio::sync::watch;

/// Proton's onion site, as its own web client names it (`packages/shared/lib/constants.ts`).
pub const ONION_HOST: &str = "protonmailrmez3lotccipshtkleegetolb73fuirgj7r4o4vfu7ozyd.onion";
/// The API beside the onion site, by the rule the web client follows: `mail` becomes `mail-api`.
pub const ONION_API: &str = "https://mail-api.protonmailrmez3lotccipshtkleegetolb73fuirgj7r4o4vfu7ozyd.onion";
/// A first connection to an onion site builds a rendezvous and took up to 45 s when measured.
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(90);
/// How long a stream waits before asking again while Tor is not ready to carry it.
const NOT_READY_PAUSE: Duration = Duration::from_millis(250);

/// How Proton is reached through Tor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Route {
    /// Proton's onion site: the connection never leaves Tor.
    #[default]
    Onion,
    /// Out of an exit relay to `mail-api.proton.me`.
    Exit,
}

impl Route {
    #[must_use]
    pub const fn api(self) -> &'static str {
        match self {
            Self::Onion => ONION_API,
            Self::Exit => crate::client::PROTON_API,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TorState {
    #[default]
    Starting,
    Ready,
    /// Tor could not start. Nothing goes out until it does.
    Failed,
}

/// What the window shows of Tor.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct TorStatus {
    pub state: TorState,
    /// How far the start has come, out of 100.
    pub percent: u8,
    /// The countries of the relays on the last circuit Proton was reached over, first hop first, as two letters,
    /// `??` where the relay's country is not known. Proton's own hops to an onion site are its, and not shown.
    pub circuit: Vec<String>,
    /// The same relays with their addresses, for the connection page alone: they never go into the journal.
    pub hops: Vec<Hop>,
}

type StatusListener = Box<dyn Fn(&TorStatus) + Send + Sync>;

pub struct Tor {
    circuits: Circuits,
    status: Mutex<TorStatus>,
    listener: Mutex<Option<StatusListener>>,
    /// The door for the app's own clients, which ask with a name and password for each purpose.
    door: SocketAddr,
    proton_secret: (String, String),
    quad9_secret: (String, String),
    /// How quickly Proton answers through Tor, for building new circuits when the one to Proton is slow.
    slow: Mutex<slow::Watch>,
}

/// Tor takes the program's own cryptography, and the first one named stays: a second start changes nothing.
fn name_the_cryptography() {
    static NAMED: Once = Once::new();
    NAMED.call_once(|| {
        if crate::tls::provider().as_ref().clone().install_default().is_err() {
            log::warn!("Tor: another cryptography was named before the app's own, and Tor uses that one");
        }
    });
}

impl Tor {
    /// Starts Tor in the background and opens the door to it. Requests that come before Tor is ready wait for it.
    pub async fn start(folder: &Path) -> Result<Arc<Self>> {
        let (door, accepting) = socks::listen().await?;
        let tor = Arc::new(Self::made(folder, arti_client::BootstrapBehavior::OnDemand, door)?);
        let entry = Entry::Passwords(vec![
            (tor.proton_secret.0.clone(), tor.proton_secret.1.clone(), Purpose::Proton),
            (tor.quad9_secret.0.clone(), tor.quad9_secret.1.clone(), Purpose::Quad9),
        ]);
        tokio::spawn(socks::serve(accepting, Arc::downgrade(&tor), entry));
        tokio::spawn(Self::follow_the_start(Arc::downgrade(&tor)));
        log::info!("Tor starting");
        Ok(tor)
    }

    /// Tor as it stands before it starts: nothing has gone to the network.
    fn made(folder: &Path, behaviour: arti_client::BootstrapBehavior, door: SocketAddr) -> Result<Self> {
        name_the_cryptography();
        let mut builder = TorClientConfig::builder();
        builder
            .storage()
            .state_dir(CfgPath::new_literal(folder.join("state")))
            .cache_dir(CfgPath::new_literal(folder.join("cache")));
        let config = builder.build().map_err(|error| Error::other(format!("Tor's settings: {error}")))?;
        let client = TorClient::builder()
            .config(config)
            .bootstrap_behavior(behaviour)
            .create_unbootstrapped()
            .map_err(|error| Error::other(format!("Tor could not start: {}", error.kind())))?;
        Ok(Self {
            circuits: Circuits::new(client),
            status: Mutex::new(TorStatus::default()),
            listener: Mutex::new(None),
            door,
            proton_secret: (random_word(), random_word()),
            quad9_secret: (random_word(), random_word()),
            slow: Mutex::new(slow::Watch::default()),
        })
    }

    async fn follow_the_start(tor: std::sync::Weak<Self>) {
        let Some(strong) = tor.upgrade() else { return };
        let client = strong.circuits.base().clone();
        drop(strong);
        let mut events = client.bootstrap_events();
        let started = Instant::now();
        let watching = {
            let tor = tor.clone();
            async move {
                let mut last = 0_u8;
                while let Some(event) = events.next().await {
                    let Some(tor) = tor.upgrade() else { return };
                    let percent = percent_of(event.as_frac());
                    if percent >= last.saturating_add(10) || event.ready_for_traffic() {
                        log::info!("Tor start: {percent}%");
                        last = percent;
                    }
                    tor.update(|status| {
                        status.percent = percent;
                        if event.ready_for_traffic() {
                            status.state = TorState::Ready;
                        }
                    });
                }
            }
        };
        tokio::spawn(watching);
        match client.bootstrap().await {
            Ok(()) => {
                log::info!("Tor is ready in {} ms", started.elapsed().as_millis());
                if let Some(tor) = tor.upgrade() {
                    tor.update(|status| {
                        status.state = TorState::Ready;
                        status.percent = 100;
                    });
                }
            }
            Err(error) => {
                log::error!("Tor did not start: {}", error.kind());
                if let Some(tor) = tor.upgrade() {
                    tor.update(|status| status.state = TorState::Failed);
                }
            }
        }
    }

    fn update(&self, change: impl FnOnce(&mut TorStatus)) {
        let status = {
            let mut status = self.status.lock();
            let before = status.clone();
            change(&mut status);
            if *status == before {
                return;
            }
            status.clone()
        };
        if let Some(listener) = self.listener.lock().as_ref() {
            listener(&status);
        }
    }

    pub fn on_status(&self, listener: StatusListener) {
        let status = self.status();
        listener(&status);
        *self.listener.lock() = Some(listener);
    }

    #[must_use]
    pub fn status(&self) -> TorStatus {
        self.status.lock().clone()
    }

    /// For the client of Proton's API: names go through Tor, and are never looked up here.
    #[must_use]
    pub fn proxy_for_proton(&self) -> String {
        proxy_url(Names::InTor, &self.proton_secret, self.door)
    }

    /// For Quad9, whose addresses are built in: the address goes into Tor, and no name is looked up anywhere.
    #[must_use]
    pub fn proxy_for_quad9(&self) -> String {
        proxy_url(Names::None, &self.quad9_secret, self.door)
    }

    /// A door for a webview, which cannot give a password. It lets through Proton's hosts only, and closes when what
    /// is given here is dropped.
    pub fn open_page_door(self: &Arc<Self>) -> Result<PageDoor> {
        PageDoor::open(Arc::downgrade(self))
    }

    /// New circuits for everything from now on, as Tor Browser's New Identity: the old ones are no longer used.
    ///
    /// Every stream open now is cut as well. An HTTP client keeps its connections alive and would otherwise go on
    /// sending over the old circuit for as long as it is busy, which is what the person asked to leave.
    pub fn new_circuits(&self) {
        let mut slow = self.slow.lock();
        for purpose in [Purpose::Proton, Purpose::Quad9, Purpose::Page] {
            self.circuits.give_up(purpose);
        }
        slow.renewed();
        drop(slow);
        self.forget_the_way();
        log::info!("Tor: new circuits from now on, the open streams cut");
    }

    /// The circuit shown in the window is given up: until Proton is reached again, there is none to show.
    fn forget_the_way(&self) {
        self.update(|status| {
            status.circuit.clear();
            status.hops.clear();
        });
    }

    /// Proton answered through Tor in `took`. When the answers have been slow, it is time to see whether the circuit
    /// is to blame, and the count given here says which circuits `judge` is then asked about.
    pub fn heard_back(&self, took: Duration) -> Option<u64> {
        // Read first: circuits renewed from here on make the count an old one, and `judge` leaves them alone.
        let asked = self.circuits.given_up(Purpose::Proton);
        self.slow.lock().heard(took, Instant::now()).then_some(asked)
    }

    /// Quad9 was asked over its own circuit to tell a slow circuit from a slow network. For the first, Proton gets new
    /// circuits, and only Proton: nothing was wrong with Quad9's, and a person may be in the middle of Proton's check
    /// on the page's. `asked` is what `heard_back` gave: circuits renewed since then are not the slow ones.
    pub fn judge(&self, asked: u64, quad9: Option<Duration>) {
        let mut slow = self.slow.lock();
        let middle = slow.middle().as_millis();
        let renewed = self.circuits.given_up(Purpose::Proton) != asked;
        let to_blame = !renewed && slow::network_works(quad9);
        if to_blame {
            self.circuits.give_up(Purpose::Proton);
            slow.renewed();
        }
        drop(slow);
        if to_blame {
            self.forget_the_way();
            log::info!(
                "Tor: Proton answered in {middle} ms in the middle while Quad9 answered in {} ms over its own circuit: new circuits to Proton",
                quad9.map_or(0, |took| took.as_millis())
            );
        } else if renewed {
            log::info!("Tor: the slow circuit to Proton was given up already");
        } else {
            log::info!(
                "Tor: Proton answered in {middle} ms in the middle, and Quad9 was slow too: the network is slow, not the circuit"
            );
        }
    }

    /// Counts the times the circuits to Proton were given up.
    #[must_use]
    pub fn cuts_to_proton(&self) -> watch::Receiver<u64> {
        self.circuits.follow(Purpose::Proton)
    }

    /// The same for Quad9.
    #[must_use]
    pub fn cuts_to_quad9(&self) -> watch::Receiver<u64> {
        self.circuits.follow(Purpose::Quad9)
    }

    /// A stream through Tor to an allowed host, and the countries of its circuit noted. With it comes what tells that
    /// its circuit was given up, from before the circuit was chosen: no moment between the two goes unseen.
    async fn connect(
        &self,
        purpose: Purpose,
        host: &str,
        port: u16,
    ) -> Result<(arti_client::DataStream, watch::Receiver<u64>)> {
        let mut cut = self.circuits.follow(purpose);
        let started = Instant::now();
        let (client, stream) = uncut(CONNECT_TIMEOUT, &mut cut, |left| {
            let client = self.circuits.client(purpose);
            async move {
                let stream = patiently(left, NOT_READY_PAUSE, || client.connect((host, port))).await?;
                Ok((client, stream))
            }
        })
        .await?;
        let hops = hops_of(&client, &stream);
        let countries: Vec<&str> = hops.iter().map(|hop| hop.country.as_str()).collect();
        log::info!(
            "Tor: a stream to {} in {} ms over {}",
            host_for_the_journal(host),
            started.elapsed().as_millis(),
            countries.join(" > ")
        );
        // What the window shows is the way to Proton: Quad9's and the page's circuits are their own.
        if purpose == Purpose::Proton {
            self.reached_over(hops, &cut);
        }
        Ok((stream, cut))
    }

    /// Proton was reached over `hops`. A circuit given up in the meantime is not shown: `new_circuits` counts first
    /// and clears after, so either the count is seen here or the clearing comes later.
    fn reached_over(&self, hops: Vec<Hop>, cut: &watch::Receiver<u64>) {
        self.update(|status| {
            if !cut.has_changed().unwrap_or(true) {
                status.circuit = hops.iter().map(|hop| hop.country.clone()).collect();
                status.hops = hops;
            }
        });
    }
}

/// A stream, waited for while Tor cannot carry it yet, for at most `limit` in all.
///
/// Tor may call itself started from the directory it kept, and still refuse a circuit until a newer one arrives: the
/// app asks at once, and was put on the waiting screen by that refusal. Not being ready is worth waiting for; any
/// other refusal is answered at once.
async fn patiently<T, E, F>(limit: Duration, pause: Duration, mut attempt: impl FnMut() -> F) -> Result<T>
where
    E: HasKind,
    F: Future<Output = std::result::Result<T, E>>,
{
    let deadline = Instant::now() + limit;
    let mut waited = false;
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        let error = match tokio::time::timeout(left, attempt()).await {
            Err(_) => return Err(Error::Network("Tor took too long to connect".to_string())),
            Ok(Ok(stream)) => return Ok(stream),
            Ok(Err(error)) => error,
        };
        let not_ready = error.kind() == arti_client::ErrorKind::BootstrapRequired;
        if !not_ready || deadline.saturating_duration_since(Instant::now()) <= pause {
            log::warn!("Tor: no stream: {}", error.kind());
            return Err(Error::Network("Tor could not connect".to_string()));
        }
        if !waited {
            log::info!("Tor: not ready to carry a stream yet, it waits");
            waited = true;
        }
        tokio::time::sleep(pause).await;
    }
}

/// Proton's hosts by their name, and anything else not at all.
fn host_for_the_journal(host: &str) -> &str {
    if socks::is_allowed(host) { host } else { "another host" }
}

fn percent_of(fraction: f32) -> u8 {
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "clamped to 0..=100 just before")]
    let percent = (fraction * 100.0).round().clamp(0.0, 100.0) as u8;
    percent
}

/// Where a name in a request is turned into an address.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Names {
    /// At the far end of the circuit: `socks5h`. With plain `socks5`, reqwest would ask the system's resolver first,
    /// and the name of every host would leave the computer outside Tor.
    InTor,
    /// The client gives addresses only, and its resolver refuses every name.
    None,
}

fn proxy_url(names: Names, (name, password): &(String, String), door: SocketAddr) -> String {
    let scheme = match names {
        Names::InTor => "socks5h",
        Names::None => "socks5",
    };
    format!("{scheme}://{name}:{password}@{door}")
}

fn random_word() -> String {
    let mut bytes = [0u8; 16];
    rand::fill(&mut bytes);
    crate::hex(&bytes)
}
