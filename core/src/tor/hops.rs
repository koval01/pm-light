//! The relays a stream goes over, as the window shows them.

use arti_client::TorClient;
use serde::Serialize;
use tor_geoip::HasCountryCode;
use tor_linkspec::HasAddrs;
use tor_proto::client::stream::ClientStreamCtrl;
use tor_rtcompat::PreferredRuntime;

/// One relay of a circuit, as Tor Browser shows it: its country and its address.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Hop {
    pub country: String,
    pub address: String,
}

/// The relays a stream goes over, as far as this side of the circuit knows them: an onion site's own hops are its.
pub(super) fn hops_of(client: &TorClient<PreferredRuntime>, stream: &arti_client::DataStream) -> Vec<Hop> {
    let Some(tunnel) = stream.client_stream_ctrl().and_then(|ctrl| ctrl.tunnel()) else { return Vec::new() };
    let directory = client.dirmgr().ok().and_then(|provider| provider.netdir(tor_netdir::Timeliness::Timely).ok());
    let mut hops = Vec::new();
    for path in tunnel.all_paths() {
        for hop in path.hops() {
            // A hop with no relay behind it is the onion service's side of the rendezvous.
            let Some(relay) = hop.as_chan_target() else { continue };
            let ip = relay.addrs().next().map(|address| address.ip());
            let country = directory
                .as_ref()
                .and_then(|directory| directory.by_ids(relay))
                .and_then(|relay| relay.country_code())
                .map(|code| code.as_ref().to_string())
                .or_else(|| country_by_address(ip))
                .unwrap_or_else(|| "??".to_string());
            let address = ip.map_or_else(String::new, |ip| ip.to_string());
            hops.push(Hop { country, address });
        }
    }
    hops
}

/// A relay's country by its address, in the database Tor carries: for a relay the directory gives none for.
pub(super) fn country_by_address(ip: Option<std::net::IpAddr>) -> Option<String> {
    let ip = ip?;
    tor_geoip::GeoipDb::new_embedded().lookup_country_code(ip).map(|code| code.as_ref().to_string())
}
