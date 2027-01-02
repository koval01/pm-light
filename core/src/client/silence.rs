//! What is done with how Proton answered, or did not: a slow circuit is judged, and a silence goes into the journal
//! with its cause, and on the direct way with a look at each step towards Proton.

use super::Transport;
use crate::{
    failure::failure,
    journal::clean_path,
    probe::{self, Target},
    tls,
};
use reqwest::Method;
use std::{
    net::SocketAddr,
    time::{Duration, Instant},
};

/// How long Quad9 is given to answer, when it is asked to tell a slow circuit from a slow network.
const QUAD9_PATIENCE: Duration = Duration::from_secs(8);
const PROTON: &str = "Proton";

/// Proton answered in `took`. Through Tor, slow answers lead to asking Quad9, over its own circuit, whether the network
/// works: if it does, the circuit to Proton is the slow part, and it gets new circuits.
pub fn heard_back(transport: &Transport, took: Duration) {
    let Some(tor) = transport.tor.as_ref() else { return };
    let Some(asked) = tor.heard_back(took) else { return };
    let (tor, quad9) = (tor.clone(), transport.dns.clone());
    tokio::spawn(async move {
        let started = Instant::now();
        let answered = tokio::time::timeout(QUAD9_PATIENCE, quad9.ping()).await;
        let quad9_took = matches!(answered, Ok(Ok(()))).then(|| started.elapsed());
        tor.judge(asked, quad9_took);
    });
}

/// The host a look may be taken at: only the direct way has one. Tor's is never gone around.
fn host_of(through_tor: bool, base: &str) -> Option<(String, u16)> {
    if through_tor {
        return None;
    }
    let url = url::Url::parse(base).ok().filter(|url| url.scheme() == "https")?;
    Some((url.host_str()?.to_string(), url.port_or_known_default()?))
}

pub fn no_answer(transport: &Transport, error: &reqwest::Error, method: &Method, path: &str, took: Duration) {
    log::warn!("{method} {}: no answer after {} ms: {}", clean_path(path), took.as_millis(), failure(error));
    let Some((host, port)) = host_of(transport.through_tor, &transport.base) else { return };
    if !probe::is_due(PROTON) {
        return;
    }
    let dns = transport.dns.clone();
    tokio::spawn(async move {
        // With no answer from the DNS server there is nowhere to look: it is that server that is looked at then.
        let Ok(found) = dns.addresses(&host).await else { return };
        let places = found.into_iter().map(|address| SocketAddr::new(address, port)).collect();
        let tls = tls::pinned_config(tls::PROTON_PINS).ok();
        probe::start(Target { label: PROTON, host: Some(host), places, tls, named: true });
    });
}

#[cfg(test)]
mod tests;
