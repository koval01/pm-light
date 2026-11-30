use super::*;

#[test]
fn every_choice_is_kept_as_itself() {
    for (at, id) in IDS.iter().enumerate() {
        assert_eq!(position(id), at);
        let kept = choice(i32::try_from(at).unwrap(), "10.0.0.1").unwrap();
        assert_eq!(kept, (*id, "10.0.0.1".to_string()));
    }
    assert!(choice(-1, "10.0.0.1").is_err() && choice(6, "10.0.0.1").is_err());
}

#[test]
fn the_window_and_the_code_count_alike() {
    assert_eq!(IDS[4], OWN);
    let page = include_str!("../../ui/dns.slint");
    for (at, name) in [
        (0, "\"Quad9\""),
        (1, "\"Cloudflare"),
        (2, "\"Google"),
        (3, "\"OpenDNS"),
        (4, "dns.own\""),
        (5, "dns.system\""),
    ] {
        let line = page.lines().find(|line| line.contains("Choice {") && line.contains(name)).unwrap();
        assert!(line.contains(&format!("root.selected == {at}")) && line.contains(&format!("root.selected = {at};")));
        let id = line.split("dns.").nth(1).unwrap();
        assert!(id.starts_with(IDS[at]), "{line}");
    }
}

#[test]
fn an_unusable_server_is_refused_only_when_it_is_the_choice() {
    for (typed, code) in [("", 1), ("dns.example", 2), ("http://10.0.0.1", 3)] {
        assert_eq!(choice(4, typed).map_err(code_of), Err(code), "{typed}");
        assert_eq!(choice(0, typed), Ok(("quad9", String::new())), "{typed}");
    }
    assert_eq!(choice(4, "  10.0.0.1 "), Ok((OWN, "10.0.0.1".to_string())));
}

#[test]
fn an_unreadable_choice_stands_at_quad9() {
    assert_eq!(position("nonsense"), 0);
    assert!(Server::of("nonsense", "10.0.0.1").is_err());
}
