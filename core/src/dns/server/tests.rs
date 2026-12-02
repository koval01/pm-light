use super::*;

#[test]
fn every_id_is_a_server_and_quad9_is_the_default() {
    let labels: Vec<&str> = IDS.iter().map(|id| Server::of(id, "10.0.0.1").unwrap().label()).collect();
    assert_eq!(
        labels,
        ["Quad9", "Cloudflare", "Google", "OpenDNS", "the person's own server, unencrypted", "the system's resolver"]
    );
    assert_eq!(Server::default(), Server::of("quad9", "").unwrap());
}

#[test]
fn an_unknown_choice_is_refused_and_never_becomes_the_system_s() {
    for id in ["", "System", "quad 9", "auto"] {
        assert!(Server::of(id, "10.0.0.1").is_err(), "{id}");
    }
    assert!(Server::of("own", "").is_err());
}

#[test]
fn an_address_alone_is_plain_dns() {
    for (typed, read) in [
        ("10.0.0.1", "10.0.0.1:53"),
        (" 192.168.1.1 ", "192.168.1.1:53"),
        ("10.0.0.1:5353", "10.0.0.1:5353"),
        ("fd00::1", "[fd00::1]:53"),
        ("[fd00::1]:5353", "[fd00::1]:5353"),
        ("127.0.0.1", "127.0.0.1:53"),
    ] {
        assert_eq!(Own::parse(typed), Ok(Own::Plain(read.parse().unwrap())), "{typed}");
    }
}

#[test]
fn a_link_is_dns_over_https() {
    for (typed, read) in [
        ("https://dns.corp.example", "https://dns.corp.example/dns-query"),
        ("https://dns.corp.example/", "https://dns.corp.example/dns-query"),
        ("https://dns.corp.example/ask", "https://dns.corp.example/ask"),
        ("https://10.0.0.1:8443/dns-query", "https://10.0.0.1:8443/dns-query"),
        ("https://[fd00::1]/dns-query", "https://[fd00::1]/dns-query"),
        ("HTTPS://DNS.Corp.Example/x?k=1", "https://dns.corp.example/x?k=1"),
    ] {
        assert_eq!(Own::parse(typed), Ok(Own::Https(read.parse().unwrap())), "{typed}");
    }
}

#[test]
fn what_cannot_be_asked_safely_is_refused() {
    for typed in [
        "http://10.0.0.1/dns-query",
        "ftp://dns.example",
        "file:///etc/hosts",
        "https://",
        "https://user@dns.example",
        "https://user:word@dns.example",
        "https://dns.example/#x",
        "https://dns.example:0/",
        "https://0.0.0.0/",
        "https://224.0.0.1/",
        "https://[::]/",
        "https://dns example/",
    ] {
        assert_eq!(Own::parse(typed), Err(Unusable::BadLink), "{typed}");
    }
    for typed in [
        "dns.corp.example",
        "localhost",
        "10.0.0",
        "10.0.0.1:0",
        "0.0.0.0",
        "255.255.255.255",
        "224.0.0.1",
        "::",
        "x y",
    ] {
        assert_eq!(Own::parse(typed), Err(Unusable::NotAnAddress), "{typed}");
    }
    assert_eq!(Own::parse("  "), Err(Unusable::Empty));
    assert_eq!(Own::parse(&format!("https://dns.example/{}", "a".repeat(400))), Err(Unusable::NotAnAddress));
}

#[test]
fn a_person_s_server_is_never_named_in_the_journal() {
    for typed in ["https://dns.corp.example", "10.0.0.1"] {
        let label = Server::of("own", typed).unwrap().label();
        assert!(!label.contains("corp") && !label.contains("10.0"), "{label}");
    }
}

#[test]
fn public_services_are_asked_over_https_at_built_in_addresses() {
    for service in [&QUAD9, &CLOUDFLARE, &GOOGLE, &OPENDNS] {
        assert_eq!(service.endpoint(), format!("https://{}/dns-query", service.host));
        let addresses = service.addresses();
        assert!(addresses.iter().any(SocketAddr::is_ipv4) && addresses.iter().any(SocketAddr::is_ipv6));
        assert!(addresses.iter().all(|address| address.port() == 443));
        assert_eq!(service.tls().unwrap().alpn_protocols, [b"h2".to_vec()]);
    }
}

#[test]
fn an_own_address_at_the_length_limit_is_taken() {
    let head = "https://dns.example/";
    let typed = format!("{head}{}", "a".repeat(LONGEST_OWN - head.len()));
    assert_eq!(typed.len(), LONGEST_OWN);
    assert!(matches!(Own::parse(&typed), Ok(Own::Https(_))));
    assert_eq!(Own::parse(&format!("{typed}a")), Err(Unusable::NotAnAddress));
}
