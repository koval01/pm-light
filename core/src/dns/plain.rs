//! Names asked without HTTPS: plain DNS of a server the person named, and the system's resolver. Both only when the
//! person chose them. Anyone on the network can change such an answer, and gains a failed connection by it: Proton's
//! keys are checked whatever the answer was.

use crate::{
    error::{Error, Result},
    failure::io_word,
};
use hickory_proto::{
    op::{Message, MessageType, OpCode, Query},
    rr::{Name, RecordType},
};
use reqwest::dns::{Addrs, Name as HostName, Resolve, Resolving};
use std::{
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpStream, UdpSocket},
    time::timeout,
};

const TRIES: usize = 3;
const PATIENCE: Duration = Duration::from_secs(3);
const SYSTEM_PATIENCE: Duration = Duration::from_secs(10);
/// Plain DNS without extensions holds 512 bytes, and a server may send more than it was asked to.
const DATAGRAM: usize = 4096;

fn silence() -> Error {
    Error::Network("the DNS lookup failed".to_string())
}

/// A question with a number of its own: without HTTPS that, the port and the question tell a true answer from a
/// made-up one.
fn question(name: &str, kind: RecordType) -> Result<(Message, Vec<u8>)> {
    let name = Name::from_utf8(name).map_err(|_| Error::InvalidAddress(name.to_string()))?;
    let mut message = Message::new(rand::random(), MessageType::Query, OpCode::Query);
    message.metadata.recursion_desired = true;
    message.add_query(Query::query(name, kind));
    let bytes = message.to_vec().map_err(Error::other_from)?;
    Ok((message, bytes))
}

/// Read off the wire a name ends in a dot, and typed it does not.
fn same_name(asked: &Name, echoed: &Name) -> bool {
    let (asked, echoed) = (asked.to_ascii(), echoed.to_ascii());
    asked.trim_end_matches('.').eq_ignore_ascii_case(echoed.trim_end_matches('.'))
}

/// The answer to this very question, and to no other.
fn answers(asked: &Message, bytes: &[u8]) -> Option<Message> {
    let answer = Message::from_vec(bytes).ok()?;
    let (question, echoed) = (asked.queries.first()?, answer.queries.first()?);
    let same = answer.metadata.id == asked.metadata.id
        && answer.metadata.message_type == MessageType::Response
        && question.query_type() == echoed.query_type()
        && same_name(question.name(), echoed.name());
    same.then_some(answer)
}

/// Asks over UDP, and over TCP for an answer too long for it.
pub async fn ask(server: SocketAddr, name: &str, kind: RecordType) -> Result<Vec<u8>> {
    let (asked, bytes) = question(name, kind)?;
    for attempt in 1..=TRIES {
        let (answer, whole) = match timeout(PATIENCE, over_udp(server, &asked, &bytes)).await {
            Ok(Ok(answered)) => answered,
            Ok(Err(error)) => {
                log::warn!("plain DNS, try {attempt}: {}", io_word(&error));
                continue;
            }
            Err(_) => {
                log::warn!("plain DNS, try {attempt}: silence for {} ms", PATIENCE.as_millis());
                continue;
            }
        };
        if whole {
            return Ok(answer);
        }
        log::debug!("plain DNS: the answer is long, and is asked for over TCP");
        return timeout(PATIENCE, over_tcp(server, &asked, &bytes)).await.unwrap_or_else(|_| {
            log::warn!("plain DNS over TCP: silence for {} ms", PATIENCE.as_millis());
            Err(silence())
        });
    }
    Err(silence())
}

/// The answer, and whether it is whole. What answers another question is passed over, and waiting goes on.
async fn over_udp(server: SocketAddr, asked: &Message, bytes: &[u8]) -> std::io::Result<(Vec<u8>, bool)> {
    let any: IpAddr = if server.is_ipv4() { Ipv4Addr::UNSPECIFIED.into() } else { Ipv6Addr::UNSPECIFIED.into() };
    let socket = UdpSocket::bind(SocketAddr::new(any, 0)).await?;
    // Connected, so that the system lets nobody else's datagram in.
    socket.connect(server).await?;
    socket.send(bytes).await?;
    let mut room = vec![0; DATAGRAM];
    loop {
        let length = socket.recv(&mut room).await?;
        let received = room.get(..length).unwrap_or_default();
        if let Some(answer) = answers(asked, received) {
            return Ok((received.to_vec(), !answer.metadata.truncation));
        }
        // Someone on the network answering in the server's place looks like this.
        log::warn!("plain DNS: {length} bytes that answer another question were passed over");
    }
}

async fn over_tcp(server: SocketAddr, asked: &Message, bytes: &[u8]) -> Result<Vec<u8>> {
    let mut stream = TcpStream::connect(server).await.inspect_err(|error| {
        log::warn!("plain DNS over TCP: {}", io_word(error));
    })?;
    let length = u16::try_from(bytes.len()).map_err(|_| silence())?;
    let mut sent = length.to_be_bytes().to_vec();
    sent.extend_from_slice(bytes);
    stream.write_all(&sent).await?;
    let mut answer = vec![0; usize::from(stream.read_u16().await?)];
    stream.read_exact(&mut answer).await?;
    if answers(asked, &answer).is_some() {
        return Ok(answer);
    }
    log::warn!("plain DNS over TCP: the answer is to another question");
    Err(silence())
}

/// The addresses the system's own resolver gives. It answers nothing else, so records of other kinds are not asked of it.
pub async fn system(name: &str) -> Result<Vec<IpAddr>> {
    let found = timeout(SYSTEM_PATIENCE, tokio::net::lookup_host((name, 0))).await.map_err(|_| silence())?;
    let found = found.map_err(|error| {
        log::warn!("the system's resolver: {}", io_word(&error));
        silence()
    })?;
    Ok(found.map(|address| address.ip()).collect())
}

/// The system's resolver, for finding the person's own server by its name.
pub struct SystemNames;

impl Resolve for SystemNames {
    fn resolve(&self, name: HostName) -> Resolving {
        Box::pin(async move {
            let found = system(name.as_str()).await.map_err(Box::new)?;
            let addresses: Addrs = Box::new(found.into_iter().map(|address| SocketAddr::new(address, 0)));
            Ok(addresses)
        })
    }
}

/// For the fuzzer: a datagram that claims to answer a question of ours.
#[cfg(feature = "fuzzing")]
pub(super) fn read_for_fuzzing(bytes: &[u8]) {
    if let Ok((asked, _)) = question("mail-api.proton.me", RecordType::A) {
        let _ = answers(&asked, bytes);
    }
}

#[cfg(test)]
mod tests;
