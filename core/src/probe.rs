//! A connection that got no answer, taken again step by step for the journal: TCP to each address, then TLS. It tells
//! a closed address from a firewall that cuts TLS off by the server's name, and both from someone in the middle.
//!
//! It goes only where the app was going anyway, sends no request, and only on the direct way: never through Tor, nor
//! around it. One of a kind in five minutes, so that a network that is down is not knocked at.

use crate::failure::{io_word, tls_word};
use parking_lot::Mutex;
use rustls::{ClientConfig, ClientConnection, pki_types::ServerName};
use std::{
    net::{SocketAddr, TcpStream},
    sync::Arc,
    time::{Duration, Instant},
};

const APART: Duration = Duration::from_mins(5);
const STEP: Duration = Duration::from_secs(6);
/// Two of each protocol say what there is to say.
const MOST: usize = 4;

/// Where a connection was going.
pub struct Target {
    /// What the journal calls it.
    pub label: &'static str,
    /// The name TLS gives the server, and none where there is no TLS.
    pub host: Option<String>,
    pub places: Vec<SocketAddr>,
    pub tls: Option<ClientConfig>,
    /// Whether the numbers may stand in the journal: not those of a server of the person's own.
    pub named: bool,
}

static LAST: Mutex<Vec<(&'static str, Instant)>> = Mutex::new(Vec::new());

/// Whether it is time to look again. Asking takes the turn.
pub fn is_due(label: &'static str) -> bool {
    take_turn(&mut LAST.lock(), label, Instant::now())
}

fn take_turn(last: &mut Vec<(&'static str, Instant)>, label: &'static str, now: Instant) -> bool {
    if let Some((_, at)) = last.iter_mut().find(|(known, _)| *known == label) {
        if now.saturating_duration_since(*at) < APART {
            return false;
        }
        *at = now;
        return true;
    }
    last.push((label, now));
    true
}

/// On a thread of its own, since each step waits for the network; nothing waits for it.
pub fn start(target: Target) {
    tokio::task::spawn_blocking(move || {
        for line in look(&target, STEP) {
            log::warn!("{line}");
        }
    });
}

/// A line for each place, made of fixed words, numbers and addresses that are built in or Proton's.
fn look(target: &Target, step: Duration) -> Vec<String> {
    let label = target.label;
    if target.places.is_empty() {
        return vec![format!("the way to {label}, step by step: no address to connect to")];
    }
    let lines = target.places.iter().take(MOST).enumerate().map(|(nth, place)| {
        let place_word = if target.named {
            place.to_string()
        } else {
            format!("address {} (IPv{})", nth + 1, if place.is_ipv4() { 4 } else { 6 })
        };
        format!("the way to {label}, step by step: {place_word}: {}", one(target, *place, step))
    });
    lines.collect()
}

fn one(target: &Target, place: SocketAddr, step: Duration) -> String {
    let started = Instant::now();
    let mut stream = match TcpStream::connect_timeout(&place, step) {
        Ok(stream) => stream,
        Err(error) => return format!("TCP failed after {} ms, {}", started.elapsed().as_millis(), io_word(&error)),
    };
    let connected = started.elapsed().as_millis();
    let (Some(tls), Some(host)) = (&target.tls, &target.host) else {
        return format!("TCP connected in {connected} ms");
    };
    let started = Instant::now();
    let outcome = handshake(&mut stream, tls, host, step);
    let took = started.elapsed().as_millis();
    match outcome {
        Ok(version) => format!("TCP connected in {connected} ms, TLS agreed on {version} in {took} ms"),
        Err(words) => format!("TCP connected in {connected} ms, then after {took} ms {words}"),
    }
}

fn handshake(stream: &mut TcpStream, tls: &ClientConfig, host: &str, step: Duration) -> Result<String, String> {
    let name = ServerName::try_from(host.to_string()).map_err(|_| "the name is not one TLS knows".to_string())?;
    let mut session = ClientConnection::new(Arc::new(tls.clone()), name).map_err(|error| tls_word(&error))?;
    let until = Instant::now() + step;
    let _ = stream.set_write_timeout(Some(step));
    while session.is_handshaking() {
        // A server that answers a byte at a time would otherwise be waited for without end.
        // No time left is refused by the socket as a wait of nothing.
        let left = until.saturating_duration_since(Instant::now());
        if stream.set_read_timeout(Some(left)).is_err() {
            return Err("TLS took too long".to_string());
        }
        while session.wants_write() {
            session.write_tls(stream).map_err(|error| format!("TLS was cut off, {}", io_word(&error)))?;
        }
        if !session.is_handshaking() {
            break;
        }
        match session.read_tls(stream) {
            Ok(0) => return Err("TLS was closed by the other side".to_string()),
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                return Err("TLS got no answer".to_string());
            }
            Err(error) if error.kind() == std::io::ErrorKind::TimedOut => return Err("TLS got no answer".to_string()),
            Err(error) => return Err(format!("TLS was cut off, {}", io_word(&error))),
        }
        session.process_new_packets().map_err(|error| tls_word(&error))?;
    }
    Ok(session.protocol_version().map_or_else(|| "a version unknown".to_string(), |version| format!("{version:?}")))
}

#[cfg(test)]
mod tests;
