//! WebRTC of Proton's page under Tor, kept from going around it.

use std::net::SocketAddr;
use wry::WebViewBuilder;

/// WebView2 takes its proxy and WebRTC's policy as arguments of its environment. wry writes these defaults itself
/// when none are given, so they are written out here with the two that matter added.
#[cfg(target_os = "windows")]
pub fn kept_to(builder: WebViewBuilder<'_>, door: SocketAddr) -> WebViewBuilder<'_> {
    use wry::WebViewBuilderExtWindows;
    builder.with_additional_browser_args(format!(
        "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --proxy-server=socks5://{door} \
         --force-webrtc-ip-handling-policy=disable_non_proxied_udp --webrtc-ip-handling-policy=disable_non_proxied_udp"
    ))
}

#[cfg(not(target_os = "windows"))]
pub const fn kept_to(builder: WebViewBuilder<'_>, _door: SocketAddr) -> WebViewBuilder<'_> {
    builder
}
