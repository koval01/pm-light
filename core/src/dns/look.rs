//! A DNS server that gave no answer, looked at step by step for the journal (`probe.rs`).

use super::{
    plain,
    server::{HTTPS_PORT, Own, Server},
};
use crate::{
    probe::{self, Target},
    tls,
};
use std::net::{IpAddr, SocketAddr};

/// Starts looking, when it is time to. The system's resolver is the system's own: there is no address to look at.
pub fn at(server: &Server) {
    if matches!(server, Server::System) || !probe::is_due(server.label()) {
        return;
    }
    let server = server.clone();
    tokio::spawn(async move {
        if let Some(target) = target(&server).await {
            probe::start(target);
        }
    });
}

async fn target(server: &Server) -> Option<Target> {
    let label = server.label();
    match server {
        Server::Public(service) => Some(Target {
            label,
            host: Some(service.host.to_string()),
            places: one_of_each_first(service.addresses()),
            tls: service.tls().ok(),
            named: true,
        }),
        Server::Own(Own::Https(url)) => {
            let host = url.host_str()?.trim_matches(['[', ']']).to_string();
            let port = url.port().unwrap_or(HTTPS_PORT);
            let found = match host.parse::<IpAddr>() {
                Ok(address) => vec![address],
                Err(_) => plain::system(&host).await.unwrap_or_default(),
            };
            let places = found.into_iter().map(|address| SocketAddr::new(address, port)).collect();
            Some(Target { label, host: Some(host), places, tls: tls::own_dns_config().ok(), named: false })
        }
        // Plain DNS is asked over UDP, where there is nothing to connect to. The same server takes TCP.
        Server::Own(Own::Plain(place)) => {
            Some(Target { label, host: None, places: vec![*place], tls: None, named: false })
        }
        Server::System => None,
    }
}

/// Only a few places are looked at: one of each protocol comes before a second of either.
fn one_of_each_first(places: Vec<SocketAddr>) -> Vec<SocketAddr> {
    let (v4, v6): (Vec<_>, Vec<_>) = places.into_iter().partition(SocketAddr::is_ipv4);
    let mut mixed = Vec::new();
    for nth in 0..v4.len().max(v6.len()) {
        mixed.extend(v4.get(nth).into_iter().chain(v6.get(nth)).copied());
    }
    mixed
}

#[cfg(test)]
mod tests;
