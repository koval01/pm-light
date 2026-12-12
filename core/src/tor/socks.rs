//! The door to Tor: a SOCKS5 server (RFC 1928, with RFC 1929's name and password) on the loopback interface, which
//! hands each connection to arti. It opens only for Proton's hosts and Quad9's addresses, so that nothing else on
//! the machine can use it as a way out, and it never looks a name up itself: the name goes into Tor as it came.
//!
//! What arrives here comes from another process and is read as hostile. Tor's own crate `tor-socksproto` reads the
//! protocol; who is let in, where they may go and how long they may take is decided here, and anything unexpected
//! closes the connection.

use super::Tor;
use crate::error::{Error, Result};
use std::{
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
    sync::Weak,
    time::Duration,
};
use subtle::ConstantTimeEq;
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    net::{TcpListener, TcpStream},
};
use tor_socksproto::{
    Buffer, Handshake, NextStep, SocksAddr, SocksAuth, SocksCmd, SocksProxyHandshake, SocksRequest, SocksStatus,
    SocksVersion,
};

/// What a client talks over: a connection, or bytes in memory for the fuzzer.
pub(super) trait Wire: AsyncRead + AsyncWrite + Unpin {}
impl<T: AsyncRead + AsyncWrite + Unpin> Wire for T {}

/// A client that does not finish asking in this time is not one of ours.
const HANDSHAKE: Duration = Duration::from_secs(10);
/// Quad9's resolver, the only address that may be asked for by number.
const QUAD9: [IpAddr; 4] = [
    IpAddr::V4(Ipv4Addr::new(9, 9, 9, 9)),
    IpAddr::V4(Ipv4Addr::new(149, 112, 112, 112)),
    IpAddr::V6(Ipv6Addr::new(0x2620, 0xfe, 0, 0, 0, 0, 0, 0xfe)),
    IpAddr::V6(Ipv6Addr::new(0x2620, 0xfe, 0, 0, 0, 0, 0, 0x9)),
];

/// Who asks, told apart by the name it gives. Each has circuits of its own, as Tor's `IsolateSOCKSAuth` keeps
/// them, so that what Proton sees and what Quad9 sees cannot be joined by the circuit they came over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Purpose {
    Proton,
    Quad9,
    /// Proton's verification page, in a webview.
    Page,
}

/// How a door lets clients in.
#[derive(Clone, Debug)]
pub(super) enum Entry {
    /// By name and password, the purpose following from the name.
    Passwords(Vec<(String, String, Purpose)>),
    /// Without a password, for one purpose: a webview cannot give one.
    Open(Purpose),
}

/// Where a connection was asked to go.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Target {
    Name(String),
    Address(IpAddr),
}

/// Proton's own hosts, and its onion site with whatever is in front of it.
pub(super) fn is_allowed(host: &str) -> bool {
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    ["proton.me", "protonmail.ch", "protonmail.com", super::ONION_HOST]
        .iter()
        .any(|own| host == *own || host.ends_with(&format!(".{own}")))
}

pub(super) fn may_go(purpose: Purpose, target: &Target, port: u16) -> bool {
    port == 443
        && match (purpose, target) {
            (Purpose::Proton | Purpose::Page, Target::Name(host)) => is_allowed(host),
            (Purpose::Quad9, Target::Address(address)) => QUAD9.contains(address),
            _ => false,
        }
}

pub(super) async fn listen() -> Result<(SocketAddr, TcpListener)> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
    let address = listener.local_addr()?;
    Ok((address, listener))
}

/// The same, from the window's thread, which cannot wait: it needs a Tokio runtime entered, as the app's is.
pub(super) fn listen_now() -> Result<(SocketAddr, TcpListener)> {
    let listener = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    listener.set_nonblocking(true)?;
    let address = listener.local_addr()?;
    Ok((address, TcpListener::from_std(listener)?))
}

/// Serves until the listener's task is dropped.
pub(super) async fn serve(listener: TcpListener, tor: Weak<Tor>, entry: Entry) {
    loop {
        let Ok((stream, peer)) = listener.accept().await else { continue };
        // Only this machine, and the bind already says so; this is the second look.
        if !peer.ip().is_loopback() {
            continue;
        }
        let (tor, entry) = (tor.clone(), entry.clone());
        tokio::spawn(async move {
            if let Err(error) = handle(stream, &tor, &entry).await {
                log::debug!("Tor door: a connection ended: {}", error.kind());
            }
        });
    }
}

pub(super) async fn handle(mut stream: TcpStream, tor: &Weak<Tor>, entry: &Entry) -> Result<()> {
    let asked = tokio::time::timeout(HANDSHAKE, handshake(&mut stream, entry))
        .await
        .map_err(|_| Error::Network("too slow".to_string()))??;
    let Some(Asked { purpose, target, port, request }) = asked else { return Ok(()) };
    if !may_go(purpose, &target, port) {
        reply(&mut stream, &request, SocksStatus::NOT_ALLOWED).await?;
        log::warn!("Tor door: a connection to a host that is not Proton's was refused");
        return Ok(());
    }
    let Some(tor) = tor.upgrade() else {
        reply(&mut stream, &request, SocksStatus::GENERAL_FAILURE).await?;
        return Ok(());
    };
    let host = match &target {
        Target::Name(name) => name.clone(),
        Target::Address(address) => address.to_string(),
    };
    let mut onward = match tor.connect(purpose, &host, port).await {
        Ok(onward) => onward,
        Err(error) => {
            reply(&mut stream, &request, SocksStatus::HOST_UNREACHABLE).await?;
            return Err(error);
        }
    };
    // Taken with the stream: a circuit given up after this point ends the stream too.
    let mut cut = tor.cut_signal();
    cut.mark_unchanged();
    drop(tor);
    reply(&mut stream, &request, SocksStatus::SUCCEEDED).await?;
    tokio::select! {
        copied = tokio::io::copy_bidirectional(&mut stream, &mut onward) => {
            copied?;
        }
        _ = cut.changed() => {
            log::debug!("Tor door: a stream cut with its circuit");
        }
    }
    Ok(())
}

/// What a client the door let in asked for. The request itself is kept, as the answer takes its shape.
pub(super) struct Asked {
    pub purpose: Purpose,
    pub target: Target,
    pub port: u16,
    request: SocksRequest,
}

/// The greeting, the password if one is asked for, and the request, read by Tor's own crate. `None` when the client
/// was turned away.
///
/// The crate takes any name and password, and says so to the client, before the door has looked at them: a wrong
/// one is refused in the answer to the request, and nothing is done in between. It also reads SOCKS4, which has no
/// password, and which the door refuses.
pub(super) async fn handshake(stream: &mut impl Wire, entry: &Entry) -> Result<Option<Asked>> {
    let request = read_request(stream).await?;
    let Some(purpose) = let_in(&request, entry) else {
        log::warn!("Tor door: a client without the right password");
        reply(stream, &request, SocksStatus::NOT_ALLOWED).await?;
        return Ok(None);
    };
    if request.command() != SocksCmd::CONNECT {
        reply(stream, &request, SocksStatus::COMMAND_NOT_SUPPORTED).await?;
        return Ok(None);
    }
    let target = match request.addr() {
        SocksAddr::Ip(address) => Target::Address(*address),
        SocksAddr::Hostname(name) if !name.as_ref().is_empty() => Target::Name(name.as_ref().to_string()),
        SocksAddr::Hostname(_) => {
            reply(stream, &request, SocksStatus::ADDRTYPE_NOT_SUPPORTED).await?;
            return Ok(None);
        }
    };
    Ok(Some(Asked { purpose, target, port: request.port(), request }))
}

/// Reads no byte past the request: what follows belongs to the connection.
async fn read_request(stream: &mut impl Wire) -> Result<SocksRequest> {
    let mut opening = SocksProxyHandshake::new();
    let mut buffer = Buffer::new_precise();
    loop {
        match opening.step(&mut buffer).map_err(|_| not_socks())? {
            NextStep::Send(answer) => stream.write_all(&answer).await?,
            NextStep::Recv(mut wanted) => {
                let count = stream.read(wanted.buf()).await?;
                wanted.note_received(count).map_err(|_| not_socks())?;
            }
            NextStep::Finished(finished) => return finished.into_output().map_err(|_| not_socks()),
        }
    }
}

fn not_socks() -> Error {
    Error::Network("not a SOCKS5 request".to_string())
}

/// What the client may use the door for, or nothing.
fn let_in(request: &SocksRequest, entry: &Entry) -> Option<Purpose> {
    if request.version() != SocksVersion::V5 {
        return None;
    }
    match (entry, request.auth()) {
        (Entry::Open(purpose), SocksAuth::NoAuth) => Some(*purpose),
        (Entry::Passwords(known), SocksAuth::Username(name, password)) => {
            // Every pair is compared whole, so that the time says nothing of which one came close.
            let mut found = None;
            for (known_name, known_password, purpose) in known {
                if same(name, known_name.as_bytes()) & same(password, known_password.as_bytes()) {
                    found = Some(*purpose);
                }
            }
            found
        }
        _ => None,
    }
}

/// The same bytes, compared in a time that does not depend on where they differ.
pub(super) fn same(given: &[u8], expected: &[u8]) -> bool {
    given.ct_eq(expected).into()
}

/// A reply with no bound address: the client has no use for one.
async fn reply(stream: &mut impl Wire, request: &SocksRequest, status: SocksStatus) -> Result<()> {
    let answer = request.reply(status, None).map_err(|_| not_socks())?;
    stream.write_all(&answer).await?;
    Ok(())
}
