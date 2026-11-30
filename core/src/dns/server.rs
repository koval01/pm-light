//! Whom names are asked of. Quad9 unless the person chose another: nothing here is ever chosen for them, since the
//! party attacking a connection could bring such a change about.

use crate::tls;
use rustls::ClientConfig;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

pub const HTTPS_PORT: u16 = 443;
const DNS_PORT: u16 = 53;
const USUAL_PATH: &str = "/dns-query";
const LONGEST_OWN: usize = 300;

/// A public service asked over HTTPS, whose addresses are built in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Service {
    pub name: &'static str,
    pub host: &'static str,
    addresses: &'static [IpAddr],
    roots: &'static [&'static str],
}

pub static QUAD9: Service = Service {
    name: "Quad9",
    host: "dns.quad9.net",
    addresses: &[
        IpAddr::V4(Ipv4Addr::new(9, 9, 9, 9)),
        IpAddr::V4(Ipv4Addr::new(149, 112, 112, 112)),
        IpAddr::V6(Ipv6Addr::new(0x2620, 0xfe, 0, 0, 0, 0, 0, 0xfe)),
        IpAddr::V6(Ipv6Addr::new(0x2620, 0xfe, 0, 0, 0, 0, 0, 0x9)),
    ],
    roots: tls::QUAD9_ROOTS,
};

pub static CLOUDFLARE: Service = Service {
    name: "Cloudflare",
    host: "cloudflare-dns.com",
    addresses: &[
        IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1)),
        IpAddr::V4(Ipv4Addr::new(1, 0, 0, 1)),
        IpAddr::V6(Ipv6Addr::new(0x2606, 0x4700, 0x4700, 0, 0, 0, 0, 0x1111)),
        IpAddr::V6(Ipv6Addr::new(0x2606, 0x4700, 0x4700, 0, 0, 0, 0, 0x1001)),
    ],
    roots: tls::CLOUDFLARE_ROOTS,
};

pub static GOOGLE: Service = Service {
    name: "Google",
    host: "dns.google",
    addresses: &[
        IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8)),
        IpAddr::V4(Ipv4Addr::new(8, 8, 4, 4)),
        IpAddr::V6(Ipv6Addr::new(0x2001, 0x4860, 0x4860, 0, 0, 0, 0, 0x8888)),
        IpAddr::V6(Ipv6Addr::new(0x2001, 0x4860, 0x4860, 0, 0, 0, 0, 0x8844)),
    ],
    roots: tls::GOOGLE_ROOTS,
};

pub static OPENDNS: Service = Service {
    name: "OpenDNS",
    host: "doh.opendns.com",
    addresses: &[
        IpAddr::V4(Ipv4Addr::new(146, 112, 41, 2)),
        IpAddr::V4(Ipv4Addr::new(208, 67, 222, 222)),
        IpAddr::V6(Ipv6Addr::new(0x2620, 0x119, 0xfc, 0, 0, 0, 0, 2)),
    ],
    roots: tls::OPENDNS_ROOTS,
};

impl Service {
    #[must_use]
    pub fn endpoint(&self) -> String {
        format!("https://{}{USUAL_PATH}", self.host)
    }

    #[must_use]
    pub fn addresses(&self) -> Vec<SocketAddr> {
        self.addresses.iter().map(|address| SocketAddr::new(*address, HTTPS_PORT)).collect()
    }

    pub fn tls(&self) -> Result<ClientConfig, rustls::Error> {
        tls::dns_config(self.roots)
    }
}

/// A server the person named themselves.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Own {
    /// DNS over HTTPS. A host that is a name is found by the system's resolver: there is no one else to ask.
    Https(url::Url),
    /// Plain DNS, which the network can read and change.
    Plain(SocketAddr),
}

/// Why an address typed for a server cannot be used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unusable {
    Empty,
    /// A name with no `https://`: plain DNS takes an IP address.
    NotAnAddress,
    /// An address over HTTP, or with a user, a password or a fragment in it.
    BadLink,
}

impl Own {
    pub fn parse(text: &str) -> Result<Self, Unusable> {
        let text = text.trim();
        if text.is_empty() {
            return Err(Unusable::Empty);
        }
        if text.len() > LONGEST_OWN {
            return Err(Unusable::NotAnAddress);
        }
        if text.contains("://") { link(text).map(Self::Https) } else { plain(text).map(Self::Plain) }
    }
}

fn link(text: &str) -> Result<url::Url, Unusable> {
    let mut url = url::Url::parse(text).map_err(|_| Unusable::BadLink)?;
    let has_secrets = !url.username().is_empty() || url.password().is_some();
    if url.scheme() != "https" || has_secrets || url.fragment().is_some() || url.port() == Some(0) {
        return Err(Unusable::BadLink);
    }
    match url.host() {
        Some(url::Host::Ipv4(address)) if can_be_asked(address.into()) => {}
        Some(url::Host::Ipv6(address)) if can_be_asked(address.into()) => {}
        Some(url::Host::Domain(name)) if !name.is_empty() => {}
        _ => return Err(Unusable::BadLink),
    }
    if url.path() == "/" {
        url.set_path(USUAL_PATH);
    }
    Ok(url)
}

fn plain(text: &str) -> Result<SocketAddr, Unusable> {
    let address = text
        .parse::<SocketAddr>()
        .or_else(|_| text.parse::<IpAddr>().map(|address| SocketAddr::new(address, DNS_PORT)))
        .map_err(|_| Unusable::NotAnAddress)?;
    if can_be_asked(address.ip()) && address.port() != 0 { Ok(address) } else { Err(Unusable::NotAnAddress) }
}

/// One host and not many, or none.
const fn can_be_asked(address: IpAddr) -> bool {
    let broadcast = matches!(address, IpAddr::V4(v4) if v4.is_broadcast());
    !address.is_unspecified() && !address.is_multicast() && !broadcast
}

/// Whom names are asked of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Server {
    Public(&'static Service),
    Own(Own),
    System,
}

impl Default for Server {
    fn default() -> Self {
        Self::Public(&QUAD9)
    }
}

/// The order a person is shown them in, and how a choice is kept.
pub const IDS: [&str; 6] = ["quad9", "cloudflare", "google", "opendns", "own", "system"];

impl Server {
    /// A kept choice. `own` is what was typed, and matters only to one's own server.
    pub fn of(id: &str, own: &str) -> Result<Self, Unusable> {
        Ok(match id {
            "quad9" => Self::Public(&QUAD9),
            "cloudflare" => Self::Public(&CLOUDFLARE),
            "google" => Self::Public(&GOOGLE),
            "opendns" => Self::Public(&OPENDNS),
            "system" => Self::System,
            "own" => Self::Own(Own::parse(own)?),
            _ => return Err(Unusable::NotAnAddress),
        })
    }

    /// What the journal calls it: a server of the person's own is never named there.
    #[must_use]
    pub const fn label(&self) -> &'static str {
        match self {
            Self::Public(service) => service.name,
            Self::Own(Own::Https(_)) => "the person's own server",
            Self::Own(Own::Plain(_)) => "the person's own server, unencrypted",
            Self::System => "the system's resolver",
        }
    }
}

#[cfg(test)]
mod tests;
