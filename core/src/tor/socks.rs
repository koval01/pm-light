//! The door to Tor: a SOCKS5 server (RFC 1928, with RFC 1929's name and password) on the loopback interface, which
//! hands each connection to arti. It opens only for Proton's hosts and Quad9's addresses, so that nothing else on
//! the machine can use it as a way out, and it never looks a name up itself: the name goes into Tor as it came.
//!
//! What arrives here comes from another process and is read as hostile. Tor's own crate `tor-socksproto` reads the
//! protocol; who is let in, where they may go and how long they may take is decided here, and anything unexpected
//! closes the connection.

use super::Tor;
use crate::{
    error::{Error, Result},
    failure::failure,
};
use std::{
    io,
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
    sync::Weak,
    time::Duration,
};
use subtle::ConstantTimeEq;
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::watch,
    task::JoinSet,
};
use tor_socksproto::{
    Buffer, Handshake, NextStep, SocksAddr, SocksAuth, SocksCmd, SocksProxyHandshake, SocksRequest, SocksStatus,
    SocksVersion,
};

/// What a client talks over: a connection, or bytes in memory for the fuzzer.
pub(super) trait Wire: AsyncRead + AsyncWrite + Unpin {}
impl<T: AsyncRead + AsyncWrite + Unpin> Wire for T {}

/// A client that does not finish asking in this time is not one of ours.
pub(super) const HANDSHAKE: Duration = Duration::from_secs(10);
/// More connections than this at once are none of ours: the next one waits until another ends, so that no program on
/// this machine can use up the files the app may have open.
const MOST_OPEN: usize = 128;
/// After the system refuses to hand over a connection. Asking again at once, while it has no files left to give,
/// would only keep a processor busy.
const REFUSED_PAUSE: Duration = Duration::from_secs(1);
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

/// Who is let in: a name, its password, and what they may use the door for.
pub(super) type Known = (String, String, Purpose);

/// A stream through Tor, and what tells that its circuit was given up.
pub(super) type Onward<S = arti_client::DataStream> = (S, watch::Receiver<u64>);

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

/// Serves until its task is dropped, and the connections it let in end with it.
pub(super) async fn serve(listener: TcpListener, tor: Weak<Tor>, known: Vec<Known>) {
    serve_each(listener, move |stream| {
        let (tor, known) = (tor.clone(), known.clone());
        async move { handle(stream, &tor, &known).await }
    })
    .await;
}

/// The same for any door: `handle` has each connection to itself.
pub(super) async fn serve_each<H>(listener: TcpListener, handle: impl Fn(TcpStream) -> H)
where
    H: Future<Output = Result<()>> + Send + 'static,
{
    serve_from(|| listener.accept(), handle).await;
}

async fn serve_from<F, H>(mut accept: impl FnMut() -> F, handle: impl Fn(TcpStream) -> H)
where
    F: Future<Output = io::Result<(TcpStream, SocketAddr)>>,
    H: Future<Output = Result<()>> + Send + 'static,
{
    let mut open = JoinSet::new();
    loop {
        let accepted = tokio::select! {
            Some(_) = open.join_next() => continue,
            accepted = accept(), if open.len() < MOST_OPEN => accepted,
        };
        match accepted {
            // Only this machine, and the bind already says so; this is the second look.
            Ok((stream, peer)) if peer.ip().is_loopback() => {
                let served = handle(stream);
                open.spawn(async move {
                    if let Err(error) = served.await {
                        log::debug!("Tor door: a connection ended: {}", error.kind());
                    }
                });
            }
            Ok(_) => {}
            Err(error) => {
                log::warn!("Tor door: no connection could be taken: {}", failure(&error));
                tokio::time::sleep(REFUSED_PAUSE).await;
            }
        }
    }
}

pub(super) async fn handle(mut stream: TcpStream, tor: &Weak<Tor>, known: &[Known]) -> Result<()> {
    let asked = tokio::time::timeout(HANDSHAKE, handshake(&mut stream, known))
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
    let onward = match tor.connect(purpose, &host, port).await {
        Ok(connected) => connected,
        Err(error) => {
            reply(&mut stream, &request, SocksStatus::HOST_UNREACHABLE).await?;
            return Err(error);
        }
    };
    drop(tor);
    reply(&mut stream, &request, SocksStatus::SUCCEEDED).await?;
    carry(stream, onward).await
}

/// What goes both ways once a connection is there, until either end closes it or its circuit is given up.
pub(super) async fn carry<S: Wire>(mut stream: impl Wire, (mut onward, mut cut): Onward<S>) -> Result<()> {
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

/// The greeting, the password, and the request, read by Tor's own crate. `None` when the client
/// was turned away.
///
/// The crate takes any name and password, and says so to the client, before the door has looked at them: a wrong
/// one is refused in the answer to the request, and nothing is done in between. It also reads SOCKS4, which has no
/// password, and which the door refuses.
pub(super) async fn handshake(stream: &mut impl Wire, known: &[Known]) -> Result<Option<Asked>> {
    let request = read_request(stream).await?;
    let Some(purpose) = let_in(&request, known) else {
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
fn let_in(request: &SocksRequest, known: &[Known]) -> Option<Purpose> {
    if request.version() != SocksVersion::V5 {
        return None;
    }
    let SocksAuth::Username(name, password) = request.auth() else { return None };
    // Every pair is compared whole, so that the time says nothing of which one came close.
    let mut found = None;
    for (known_name, known_password, purpose) in known {
        if same(name, known_name.as_bytes()) & same(password, known_password.as_bytes()) {
            found = Some(*purpose);
        }
    }
    found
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

#[cfg(test)]
mod tests;
