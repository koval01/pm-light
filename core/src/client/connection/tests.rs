use super::*;
use crate::{
    dns::server::{Own, Server},
    test_server::{redirecting, serve},
};

/// Proton's API does not redirect, and a redirect followed would carry the session's headers to wherever it points.
#[tokio::test(flavor = "multi_thread")]
async fn a_redirect_is_never_followed() {
    let elsewhere = serve(|_, _| Some((200, "{}")));
    let sending = redirecting(&elsewhere);
    let dns = Arc::new(Dns::new(&Server::Own(Own::Plain("127.0.0.1:9".parse().unwrap()))).unwrap());
    let tls = crate::tls::pinned_config(crate::tls::PROTON_PINS).unwrap();
    let client = http_client_with(&sending.base, tls, None, &dns).unwrap();
    let answer = client.get(format!("{}/core/v4/users", sending.base)).send().await.unwrap();
    assert_eq!(answer.status().as_u16(), 307);
    assert!(elsewhere.seen.lock().is_empty(), "the redirect was followed");
}
