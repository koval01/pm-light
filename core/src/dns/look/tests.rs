use super::*;
use crate::dns::server::{CLOUDFLARE, GOOGLE, OPENDNS, QUAD9};

#[tokio::test]
async fn a_public_service_is_looked_at_under_its_own_trust() {
    for service in [&QUAD9, &CLOUDFLARE, &GOOGLE, &OPENDNS] {
        let target = target(&Server::Public(service)).await.unwrap();
        assert!(target.named && target.tls.is_some());
        assert_eq!(target.host.as_deref(), Some(service.host));
        assert!(target.places[0].is_ipv4() && target.places[1].is_ipv6());
        assert_eq!(target.places.len(), service.addresses().len());
    }
}

#[tokio::test]
async fn the_person_s_own_server_is_looked_at_and_never_named() {
    for (typed, place, has_tls) in [
        ("10.0.0.1", "10.0.0.1:53", false),
        ("[fd00::1]:5353", "[fd00::1]:5353", false),
        ("https://10.0.0.1", "10.0.0.1:443", true),
        ("https://[fd00::1]:8443/x", "[fd00::1]:8443", true),
    ] {
        let target = target(&Server::of("own", typed).unwrap()).await.unwrap();
        assert!(!target.named, "{typed}");
        assert_eq!(target.places, [place.parse().unwrap()], "{typed}");
        assert_eq!(target.tls.is_some(), has_tls, "{typed}");
        assert!(!target.label.contains("10.") && !target.label.contains("fd00"));
    }
}

#[tokio::test]
async fn the_system_s_resolver_is_left_alone() {
    assert!(target(&Server::System).await.is_none());
}
