//! Proton's page under Tor: by way of the door that belongs to it, and with WebRTC kept from going around it.

use pm_light_core::tor::PageWay;
use wry::{ProxyConfig, ProxyEndpoint, WebViewBuilder};

/// The page by way of its door, with the password the door asks for. Without a door, as it always was.
pub fn through_tor(builder: WebViewBuilder<'_>, way: Option<PageWay>) -> WebViewBuilder<'_> {
    let Some(PageWay { address, name, password }) = way else { return builder };
    let (host, port) = (address.ip().to_string(), address.port().to_string());
    let proxy = ProxyConfig::Http(ProxyEndpoint { host, port, login: Some((name, password)) });
    let builder = crate::switches::without_peer_connections(builder).with_proxy_config(proxy);
    #[cfg(target_os = "windows")]
    let builder = wry::WebViewBuilderExtWindows::with_additional_browser_args(builder, arguments(address));
    builder
}

/// WebView2 takes its proxy and WebRTC's policy as arguments of its environment. wry writes these defaults itself
/// when none are given, so they are written out here with the two that matter added. The password is no argument, which
/// other programs could read: wry gives it when WebView2 asks.
#[cfg(any(target_os = "windows", test))]
pub(super) fn arguments(door: std::net::SocketAddr) -> String {
    format!(
        "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --proxy-server=http://{door} \
         --force-webrtc-ip-handling-policy=disable_non_proxied_udp --webrtc-ip-handling-policy=disable_non_proxied_udp"
    )
}
