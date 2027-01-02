//! The door for Proton's page in a webview: an HTTP proxy that knows `CONNECT` alone, and asks for a name and a
//! password (RFC 9110). Every system's web engine gives an HTTP proxy its password; WebView2 gives a SOCKS5 one none.
//!
//! What arrives here comes from another process and is read as hostile. `hyper` reads the protocol; who is let in,
//! where they may go, and how much and how long they may ask is decided here.

use super::socks::{HANDSHAKE, Onward, Purpose, Target, Wire, carry, may_go, same};
use crate::error::{Error, Result};
use base64::{Engine, engine::general_purpose::STANDARD};
use hyper::{
    Method, Request, Response, StatusCode, header,
    server::conn::http1,
    service::service_fn,
    upgrade::{self, OnUpgrade},
};
use hyper_util::rt::{TokioIo, TokioTimer};
use parking_lot::Mutex;
use std::convert::Infallible;

/// The least `hyper` takes, and far more than an engine's request for a connection.
const LONGEST_HEAD: usize = 8 * 1024;
const MOST_HEADERS: usize = 32;
const SCHEME: &[u8] = b"basic ";

/// A name and a password, as they stand in a request.
pub(super) fn credentials(name: &str, password: &str) -> String {
    STANDARD.encode(format!("{name}:{password}"))
}

/// Serves one connection: any number of questions, then the one that is let in, and what goes over it. `connect` makes
/// the way to a host and port that may be reached.
pub(super) async fn handle<S, F>(
    stream: impl Wire + Send + 'static,
    known: &str,
    connect: impl Fn(String, u16) -> F + Send + Sync,
) -> Result<()>
where
    S: Wire + Send,
    F: Future<Output = Result<Onward<S>>> + Send,
{
    let way = Mutex::new(None);
    let service = service_fn(|request| answer(request, known, &connect, &way));
    http1::Builder::new()
        .timer(TokioTimer::new())
        .header_read_timeout(HANDSHAKE)
        .max_buf_size(LONGEST_HEAD)
        .max_headers(MOST_HEADERS)
        .serve_connection(TokioIo::new(stream), service)
        .with_upgrades()
        .await
        .map_err(|_| not_http())?;
    let opened = way.lock().take();
    let Some((stream, onward)) = opened else { return Ok(()) };
    let stream = stream.await.map_err(|_| not_http())?;
    carry(TokioIo::new(stream), onward).await
}

fn not_http() -> Error {
    Error::Network("not a request for a connection".to_string())
}

/// Says that a connection is there only once it is, and leaves it in `way`.
async fn answer<B, S, F>(
    mut request: Request<B>,
    known: &str,
    connect: &(impl Fn(String, u16) -> F + Sync),
    way: &Mutex<Option<(OnUpgrade, Onward<S>)>>,
) -> std::result::Result<Response<String>, Infallible>
where
    B: Send,
    S: Send,
    F: Future<Output = Result<Onward<S>>> + Send,
{
    let (host, port) = match let_in(&request, known) {
        Ok(place) => place,
        Err(status) => return Ok(said(status)),
    };
    match connect(host, port).await {
        Ok(onward) => {
            *way.lock() = Some((upgrade::on(&mut request), onward));
            Ok(said(StatusCode::OK))
        }
        Err(error) => {
            log::debug!("the page's door: no connection: {}", error.kind());
            Ok(said(StatusCode::BAD_GATEWAY))
        }
    }
}

fn said(status: StatusCode) -> Response<String> {
    let mut response = Response::new(String::new());
    *response.status_mut() = status;
    if status == StatusCode::PROXY_AUTHENTICATION_REQUIRED {
        let asks = header::HeaderValue::from_static("Basic realm=\"PM Light\"");
        response.headers_mut().insert(header::PROXY_AUTHENTICATE, asks);
    }
    response
}

/// Where a request may go, or what it is refused with. The password comes first: without it nothing is said of the rest.
fn let_in<B>(request: &Request<B>, known: &str) -> std::result::Result<(String, u16), StatusCode> {
    if !knows(request, known) {
        return Err(StatusCode::PROXY_AUTHENTICATION_REQUIRED);
    }
    if request.method() != Method::CONNECT {
        return Err(StatusCode::METHOD_NOT_ALLOWED);
    }
    let place = request.uri().authority().ok_or(StatusCode::BAD_REQUEST)?;
    let (host, port) = (place.host().to_string(), place.port_u16().ok_or(StatusCode::BAD_REQUEST)?);
    if !may_go(Purpose::Page, &Target::Name(host.clone()), port) {
        log::warn!("the page's door: a connection to a host that is not Proton's was refused");
        return Err(StatusCode::FORBIDDEN);
    }
    Ok((host, port))
}

/// Whether the request carries the password, once.
fn knows<B>(request: &Request<B>, known: &str) -> bool {
    let mut given = request.headers().get_all(header::PROXY_AUTHORIZATION).iter();
    let (Some(value), None) = (given.next(), given.next()) else { return false };
    let right = value
        .as_bytes()
        .split_at_checked(SCHEME.len())
        .is_some_and(|(scheme, word)| scheme.eq_ignore_ascii_case(SCHEME) && same(word, known.as_bytes()));
    if !right {
        log::warn!("the page's door: a client without the right password");
    }
    right
}

/// For the fuzzer: a whole connection, with no Tor behind it. It is let in by what a request has to carry, `p:word` as
/// it is sent, so that the fuzzer can find it. The app's own doors have random ones.
#[cfg(feature = "fuzzing")]
pub(super) async fn read_for_fuzzing(stream: tokio::io::DuplexStream) {
    let nowhere = |_, _| std::future::ready(Err::<Onward, _>(Error::other("no Tor here")));
    let _ = tokio::time::timeout(std::time::Duration::from_secs(1), handle(stream, "cDp3b3Jk", nowhere)).await;
}

#[cfg(test)]
mod tests;
