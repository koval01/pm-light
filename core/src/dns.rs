//! Every name this client looks up goes to one server, and nowhere else: Quad9 over DNS-over-HTTPS, unless the person
//! chose another (`server.rs`). It is chosen once per start.
//!
//! There is no fallback, to the system's resolver or from one server to another: that would hand the lookup back to
//! whoever controls the network. The public services' addresses are built in, since finding them would need DNS already.

mod look;
mod plain;
pub mod server;

use crate::{
    error::{Error, Result},
    failure::failure,
    tls,
};
use hickory_proto::{
    op::{Message, MessageType, OpCode, Query, ResponseCode},
    rr::{Name, RData, Record, RecordType},
};
use parking_lot::Mutex;
use reqwest::dns::{Addrs, Name as HostName, Resolve, Resolving};
use server::{Own, QUAD9, Server, Service};
use std::{
    collections::HashMap,
    net::{IpAddr, SocketAddr},
    sync::Arc,
    time::{Duration, Instant},
};

const MESSAGE_TYPE: &str = "application/dns-message";
/// The longest a DNS message can be.
const LONGEST_ANSWER: usize = 65_535;
const TIMEOUT: Duration = Duration::from_secs(10);
/// Through Tor a circuit is built first, and the question then has its usual time.
const THROUGH_TOR: Duration = Duration::from_secs(crate::tor::CONNECT_TIMEOUT.as_secs() + TIMEOUT.as_secs());
const MIN_CACHE_SECONDS: u32 = 30;
const MAX_CACHE_SECONDS: u32 = 300;

fn seconds_to_keep(records: &[Record]) -> u32 {
    let shortest = records.iter().map(|record| record.ttl).min().unwrap_or(MIN_CACHE_SECONDS);
    shortest.clamp(MIN_CACHE_SECONDS, MAX_CACHE_SECONDS)
}

fn encode_query(name: &str, kind: RecordType) -> Result<Vec<u8>> {
    let name = Name::from_utf8(name).map_err(|_| Error::InvalidAddress(name.to_string()))?;
    // Id 0, as RFC 8484 asks of DNS over HTTPS, so that answers can be cached.
    let mut message = Message::new(0, MessageType::Query, OpCode::Query);
    message.metadata.recursion_desired = true;
    message.add_query(Query::query(name, kind));
    message.to_vec().map_err(Error::other_from)
}

#[cfg(test)]
fn decode_answer(bytes: &[u8]) -> Result<Vec<Record>> {
    decode(bytes).map(|(_, records)| records)
}

/// A name that does not exist is an empty answer, and anything else that went wrong is an error.
fn decode(bytes: &[u8]) -> Result<(ResponseCode, Vec<Record>)> {
    let message = Message::from_vec(bytes).map_err(|_| Error::other("A broken DNS answer"))?;
    match message.metadata.response_code {
        code @ (ResponseCode::NoError | ResponseCode::NXDomain) => Ok((code, message.answers)),
        _ => Err(Error::Network("the DNS lookup failed".to_string())),
    }
}

/// Proton's own hosts may be named in the journal. Any other name is a recipient's domain or the
/// person's own, and says who they write to.
pub(crate) fn is_protons(host: &str) -> bool {
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    ["proton.me", "protonmail.ch", "protonmail.com"]
        .iter()
        .any(|own| host == *own || host.ends_with(&format!(".{own}")))
}

/// What an answer held, as the journal may tell it: every record of Proton's, and of anyone else's
/// only how many of each kind, since an MX or TXT record can name a company.
fn summary(records: &[Record], protons: bool) -> String {
    if records.is_empty() {
        return "nothing".to_string();
    }
    if protons {
        return records
            .iter()
            .map(|record| format!("{} {} (ttl {} s)", record.record_type(), record.data, record.ttl))
            .collect::<Vec<_>>()
            .join(", ");
    }
    let mut kinds: Vec<(RecordType, usize)> = Vec::new();
    for record in records {
        match kinds.iter_mut().find(|(kind, _)| *kind == record.record_type()) {
            Some((_, count)) => *count += 1,
            None => kinds.push((record.record_type(), 1)),
        }
    }
    kinds.iter().map(|(kind, count)| format!("{count} {kind}")).collect::<Vec<_>>().join(", ")
}

/// Mail goes to the MX hosts, or with none to the domain itself. An MX of "." says no mail at all.
fn takes_mail(hosts: &[(u16, String)], has_address: bool) -> bool {
    if hosts.is_empty() { has_address } else { hosts.iter().any(|(_, host)| !host.trim_end_matches('.').is_empty()) }
}

fn addresses(records: &[Record]) -> Vec<IpAddr> {
    records
        .iter()
        .filter_map(|record| match &record.data {
            RData::A(address) => Some(IpAddr::V4(address.0)),
            RData::AAAA(address) => Some(IpAddr::V6(address.0)),
            _ => None,
        })
        .collect()
}

fn texts(records: &[Record]) -> Vec<String> {
    records
        .iter()
        .filter_map(|record| match &record.data {
            RData::TXT(text) => {
                let parts = text.txt_data.iter().flat_map(|part| part.iter().copied()).collect::<Vec<u8>>();
                Some(String::from_utf8_lossy(&parts).into_owned())
            }
            _ => None,
        })
        .collect()
}

fn mail_hosts(records: &[Record]) -> Vec<(u16, String)> {
    records
        .iter()
        .filter_map(|record| match &record.data {
            RData::MX(mx) => Some((mx.preference, mx.exchange.to_ascii())),
            _ => None,
        })
        .collect()
}

fn aliases(records: &[Record]) -> Vec<String> {
    records
        .iter()
        .filter_map(|record| match &record.data {
            RData::CNAME(alias) => Some(alias.0.to_ascii()),
            _ => None,
        })
        .collect()
}

type Cache = Arc<Mutex<HashMap<String, (Vec<IpAddr>, Instant)>>>;

/// Refuses every name. Under Tor nothing is looked up on this machine, and a connection that tried would fail here
/// instead of going out.
pub struct NoLookups;

impl Resolve for NoLookups {
    fn resolve(&self, _name: HostName) -> Resolving {
        log::error!("a name was to be looked up outside Tor, and was not");
        Box::pin(async { Err(Box::new(Error::Network("no lookups outside Tor".to_string())).into()) })
    }
}

/// How the server is asked.
#[derive(Clone)]
enum Road {
    Https { http: Arc<crate::tor::Connections>, endpoint: String, looked_at: Option<Server> },
    Plain(SocketAddr),
    System,
}

impl Road {
    /// Each step towards a server that gave no answer, for the journal. Through Tor nothing is looked at.
    fn look(&self) {
        match self {
            Self::Https { looked_at: Some(server), .. } => look::at(server),
            Self::Plain(place) => look::at(&Server::Own(Own::Plain(*place))),
            Self::Https { looked_at: None, .. } | Self::System => {}
        }
    }
}

pub struct Dns {
    road: Road,
    label: &'static str,
    cache: Cache,
}

fn https_client(tls: rustls::ClientConfig) -> reqwest::ClientBuilder {
    reqwest::Client::builder()
        .use_preconfigured_tls(tls)
        .https_only(true)
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(TIMEOUT)
}

impl Dns {
    pub fn new(server: &Server) -> Result<Self> {
        let road = match server {
            Server::Public(service) => Self::to_service(service, &service.addresses())?,
            Server::Own(Own::Https(url)) => {
                let tls = tls::own_dns_config().map_err(Error::other_from)?;
                let http = https_client(tls).dns_resolver(Arc::new(plain::SystemNames)).build()?;
                Road::Https {
                    http: Arc::new(crate::tor::Connections::fixed(http)),
                    endpoint: url.to_string(),
                    looked_at: Some(server.clone()),
                }
            }
            Server::Own(Own::Plain(address)) => Road::Plain(*address),
            Server::System => Road::System,
        };
        log::info!("names are asked of {}", server.label());
        Ok(Self { road, label: server.label(), cache: Arc::default() })
    }

    fn to_service(service: &'static Service, addresses: &[SocketAddr]) -> Result<Road> {
        let tls = service.tls().map_err(Error::other_from)?;
        let http = https_client(tls).resolve_to_addrs(service.host, addresses).build()?;
        Ok(Road::Https {
            http: Arc::new(crate::tor::Connections::fixed(http)),
            endpoint: service.endpoint(),
            looked_at: Some(Server::Public(service)),
        })
    }

    /// Quad9 through Tor, whatever was chosen for going directly: its built-in address goes into Tor as a number, on
    /// circuits of its own, and no name is looked up anywhere on the way.
    pub fn through(tor: &crate::tor::Tor) -> Result<Self> {
        let tls = QUAD9.tls().map_err(Error::other_from)?;
        let proxy = tor.proxy_for_quad9();
        let http = crate::tor::Connections::following(tor.cuts_to_quad9(), move || {
            Ok(reqwest::Client::builder()
                .use_preconfigured_tls(tls.clone())
                .resolve_to_addrs(QUAD9.host, &QUAD9.addresses())
                .dns_resolver(Arc::new(NoLookups))
                .proxy(reqwest::Proxy::all(&proxy)?)
                .https_only(true)
                .redirect(reqwest::redirect::Policy::none())
                .connect_timeout(crate::tor::CONNECT_TIMEOUT)
                .timeout(THROUGH_TOR)
                .build()?)
        })?;
        Ok(Self {
            road: Road::Https { http: Arc::new(http), endpoint: QUAD9.endpoint(), looked_at: None },
            label: QUAD9.name,
            cache: Arc::default(),
        })
    }

    async fn ask(&self, name: &str, kind: RecordType) -> Result<Vec<Record>> {
        Self::ask_along(&self.road, self.label, name, kind).await
    }

    async fn ask_along(road: &Road, label: &str, name: &str, kind: RecordType) -> Result<Vec<Record>> {
        let protons = is_protons(name);
        let asked = if protons { name } else { "a name of the person's" };
        log::debug!("{label} <- {kind} {asked}");
        let started = Instant::now();
        let decoded = match road {
            Road::Https { http, endpoint, .. } => over_https(&http.client(), endpoint, name, kind).await,
            Road::Plain(server) => plain::ask(*server, name, kind).await.and_then(|bytes| decode(&bytes)),
            Road::System => from_the_system(name, kind).await,
        };
        let elapsed = started.elapsed().as_millis();
        match &decoded {
            Ok((code, records)) => {
                log::debug!("{label} -> {kind} {asked}: {code} in {elapsed} ms, {}", summary(records, protons));
            }
            Err(error) => log::warn!("{label} -> {kind} {asked}: no answer in {elapsed} ms, {}", error.kind()),
        }
        if matches!(decoded, Err(Error::Network(_) | Error::Untrusted)) {
            road.look();
        }
        decoded.map(|(_, records)| records)
    }

    /// The addresses of a name, as a connection would find them.
    pub async fn addresses(&self, name: &str) -> Result<Vec<IpAddr>> {
        Self::addresses_of(self.road.clone(), self.label, self.cache.clone(), name.to_string()).await
    }

    /// A real question, so that the time is that of a real answer.
    pub async fn ping(&self) -> Result<()> {
        self.ask("mail-api.proton.me", RecordType::A).await.map(drop)
    }

    pub async fn txt(&self, name: &str) -> Result<Vec<String>> {
        Ok(texts(&self.ask(name, RecordType::TXT).await?))
    }

    pub async fn mx(&self, name: &str) -> Result<Vec<(u16, String)>> {
        Ok(mail_hosts(&self.ask(name, RecordType::MX).await?))
    }

    /// Whether a domain can receive mail at all. A failed lookup is an error, not a no.
    pub async fn accepts_mail(&self, name: &str) -> Result<bool> {
        let hosts = self.mx(name).await?;
        let has_address = hosts.is_empty() && !self.ask(name, RecordType::A).await?.is_empty();
        Ok(takes_mail(&hosts, has_address))
    }

    pub async fn cname(&self, name: &str) -> Result<Vec<String>> {
        Ok(aliases(&self.ask(name, RecordType::CNAME).await?))
    }

    async fn addresses_of(road: Road, label: &'static str, cache: Cache, name: String) -> Result<Vec<IpAddr>> {
        if let Some((known, until)) = cache.lock().get(&name)
            && still_kept(*until)
        {
            let left = until.saturating_duration_since(Instant::now()).as_secs();
            log::debug!("{label} not asked: the answer is kept for {left} s more");
            return Ok(known.clone());
        }
        let (v4, v6) = futures::join!(
            Self::ask_along(&road, label, &name, RecordType::A),
            Self::ask_along(&road, label, &name, RecordType::AAAA),
        );
        let records: Vec<Record> = match (v4, v6) {
            (Ok(mut v4), Ok(v6)) => {
                v4.extend(v6);
                v4
            }
            (Ok(only), Err(_)) | (Err(_), Ok(only)) => only,
            (Err(error), Err(_)) => return Err(error),
        };
        let found = addresses(&records);
        let until = Instant::now() + Duration::from_secs(u64::from(seconds_to_keep(&records)));
        cache.lock().insert(name, (found.clone(), until));
        Ok(found)
    }
}

fn still_kept(until: Instant) -> bool {
    until > Instant::now()
}

/// A block page is one: text where a DNS message should be.
fn looks_like_text(bytes: &[u8]) -> bool {
    bytes.first().is_some_and(|first| *first == b'<' || *first == b'{')
}

async fn over_https(
    http: &reqwest::Client,
    endpoint: &str,
    name: &str,
    kind: RecordType,
) -> Result<(ResponseCode, Vec<Record>)> {
    let sent = http
        .post(endpoint)
        .header("content-type", MESSAGE_TYPE)
        .header("accept", MESSAGE_TYPE)
        .body(encode_query(name, kind)?)
        .send();
    let mut response = sent.await.inspect_err(|error| {
        log::warn!("the DNS server did not answer: {}", failure(error));
    })?;
    if !response.status().is_success() {
        log::warn!("the DNS server answered HTTP {}", response.status().as_u16());
        return Err(Error::Network("the DNS lookup failed".to_string()));
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        if bytes.len() + chunk.len() > LONGEST_ANSWER {
            return Err(Error::other("A DNS answer too long to be one"));
        }
        bytes.extend_from_slice(&chunk);
    }
    let decoded = decode(&bytes);
    if decoded.is_err() {
        log::warn!("the DNS server's answer is of no use: {} bytes, text: {}", bytes.len(), looks_like_text(&bytes));
    }
    decoded
}

/// The system's resolver answers with addresses alone. Anything else is an error, and so is never taken for a no.
async fn from_the_system(name: &str, kind: RecordType) -> Result<(ResponseCode, Vec<Record>)> {
    if !matches!(kind, RecordType::A | RecordType::AAAA) {
        return Err(Error::Network("the system's resolver answers with addresses alone".to_string()));
    }
    let owner = Name::from_utf8(name).map_err(|_| Error::InvalidAddress(name.to_string()))?;
    let found = plain::system(name).await?;
    let records = of_kind(found, kind).map(|data| Record::from_rdata(owner.clone(), MIN_CACHE_SECONDS, data)).collect();
    Ok((ResponseCode::NoError, records))
}

/// The system gives addresses of both kinds at once, and a question is for one of them.
fn of_kind(found: Vec<IpAddr>, kind: RecordType) -> impl Iterator<Item = RData> {
    found.into_iter().filter_map(move |address| match (address, kind) {
        (IpAddr::V4(v4), RecordType::A) => Some(RData::A(v4.into())),
        (IpAddr::V6(v6), RecordType::AAAA) => Some(RData::AAAA(v6.into())),
        _ => None,
    })
}

impl Resolve for Dns {
    fn resolve(&self, name: HostName) -> Resolving {
        let (road, label, cache) = (self.road.clone(), self.label, self.cache.clone());
        Box::pin(async move {
            let found = Self::addresses_of(road, label, cache, name.as_str().to_string()).await.map_err(Box::new)?;
            if found.is_empty() {
                return Err(Box::new(Error::Network("the name has no address".to_string())).into());
            }
            let addresses: Addrs = Box::new(found.into_iter().map(|address| SocketAddr::new(address, 0)));
            Ok(addresses)
        })
    }
}

/// For the fuzzer (fuzz/): an answer from any server, read as every way of asking reads one.
#[cfg(feature = "fuzzing")]
pub(crate) fn read_for_fuzzing(bytes: &[u8]) {
    if let Ok((_, records)) = decode(bytes) {
        let hosts = mail_hosts(&records);
        let _ = (addresses(&records), texts(&records), aliases(&records), seconds_to_keep(&records));
        let _ = (summary(&records, true), summary(&records, false), takes_mail(&hosts, true));
    }
    plain::read_for_fuzzing(bytes);
}

#[cfg(test)]
mod tests;
