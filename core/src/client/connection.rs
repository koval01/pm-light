//! How the client reaches Proton: an HTTP client that looks names up through one DNS server, or through a proxy that
//! looks up everything itself, with no redirects followed, dead connections found in seconds, and no answer read past
//! a limit.

use super::user_agent;
use crate::{
    dns::Dns,
    error::{Error, Result},
};
use reqwest::Response;
use std::{sync::Arc, time::Duration};

const KEEP_ALIVE: Duration = Duration::from_secs(25);
const KEEP_ALIVE_WAIT: Duration = Duration::from_secs(10);

const PROXY_VARIABLES: [&str; 4] = ["HTTPS_PROXY", "https_proxy", "ALL_PROXY", "all_proxy"];

/// With a proxy, every connection goes through it and nothing is looked up here; with none, the DNS server chosen does.
pub fn http_client_with(
    base: &str,
    tls: rustls::ClientConfig,
    proxy: Option<&str>,
    dns: &Arc<Dns>,
) -> Result<reqwest::Client> {
    let builder = reqwest::Client::builder()
        .user_agent(user_agent())
        .timeout(Duration::from_secs(120))
        .use_preconfigured_tls(tls)
        .https_only(base.starts_with("https:"))
        // A dead connection is found in seconds, and not by every request stuck on it.
        .http2_keep_alive_interval(KEEP_ALIVE)
        .http2_keep_alive_timeout(KEEP_ALIVE_WAIT)
        .http2_keep_alive_while_idle(true)
        // Proton's API does not redirect. Following one would carry the session's headers along.
        .redirect(reqwest::redirect::Policy::none());
    if proxy.is_none() && PROXY_VARIABLES.iter().any(|variable| std::env::var_os(variable).is_some()) {
        log::info!("the environment names a proxy, which is not used");
    }
    let builder = match proxy {
        // A proxy from the environment would resolve names itself and sit in the connection.
        None => builder.no_proxy().dns_resolver(dns.clone()).connect_timeout(Duration::from_secs(20)),
        Some(proxy) => builder
            .proxy(reqwest::Proxy::all(proxy)?)
            .dns_resolver(Arc::new(crate::dns::NoLookups))
            .connect_timeout(crate::tor::CONNECT_TIMEOUT),
    };
    Ok(builder.build()?)
}

/// The whole body of an answer, but no more than `most` bytes of it: a server that sends more is refused before the
/// rest is read. Even a pinned server's answer is not trusted with the memory of the machine.
pub(super) async fn whole(mut response: Response, most: usize) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        if chunk.len() > most.saturating_sub(bytes.len()) {
            return Err(Error::other("an answer larger than any Proton gives"));
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests;
