use super::super::tests::{finishes, signed_in_at};
use crate::test_server::{Server, serve};

/// Proton, for an account described by `user`: it refuses the domains of anyone but an admin, as it does.
fn proton_for(user: &'static str) -> Server {
    serve(move |path, _| {
        let admin = user.contains(r#""Role":2"#);
        Some(match path.split('?').next().unwrap_or_default() {
            "/core/v4/users" => (200, format!(r#"{{"Code":1000,"User":{user}}}"#)),
            "/core/v4/domains" if admin => {
                (200, r#"{"Code":1000,"Domains":[{"DomainName":"own.example","State":1}]}"#.to_string())
            }
            "/core/v4/domains" => (403, r#"{"Code":2026,"Error":"Permission denied"}"#.to_string()),
            _ => (500, String::new()),
        })
    })
}

fn asked_for_domains(server: &Server) -> bool {
    server.seen.lock().iter().any(|seen| seen.starts_with("/core/v4/domains"))
}

#[test]
fn a_free_account_is_not_asked_for_domains() {
    let server = proton_for(r#"{"Subscribed":0,"Role":0}"#);
    let service = signed_in_at(&server.base);
    assert!(finishes(async move { service.domains().await }).unwrap().is_empty());
    assert!(!asked_for_domains(&server));
}

#[test]
fn a_member_of_an_organization_is_not_asked_for_its_domains() {
    let server = proton_for(r#"{"Subscribed":1,"Role":1}"#);
    let service = signed_in_at(&server.base);
    assert!(finishes(async move { service.domains().await }).unwrap().is_empty());
    assert!(!asked_for_domains(&server));
}

#[test]
fn an_admin_is_asked_for_domains() {
    let server = proton_for(r#"{"Subscribed":1,"Role":2}"#);
    let service = signed_in_at(&server.base);
    let found = finishes(async move { service.domains().await }).unwrap();
    assert_eq!(found.iter().map(|domain| domain.name.as_str()).collect::<Vec<_>>(), ["own.example"]);
    assert!(asked_for_domains(&server));
}

#[test]
fn without_the_account_the_domains_are_not_guessed() {
    let server = serve(|_, _| Some((500, "")));
    let service = signed_in_at(&server.base);
    assert!(finishes(async move { service.domains().await }).is_err());
    assert!(!asked_for_domains(&server));
}

/// Proton that refuses every change, as it does one it will not make.
fn refusing() -> Server {
    serve(|_, _| Some((422, r#"{"Code":2001,"Error":"Refused"}"#)))
}

#[test]
fn a_refused_removal_is_not_reported_as_done() {
    let server = refusing();
    let service = signed_in_at(&server.base);
    let (rule, forwarding) =
        finishes(
            async move { (service.remove_sender_rule("rule").await, service.delete_forwarding("forwarding").await) },
        );
    assert!(rule.is_err() && forwarding.is_err());
    let seen = server.seen.lock().clone();
    assert!(seen.iter().any(|path| path == "/mail/v4/incomingdefaults/delete"));
    assert!(seen.iter().any(|path| path == "/mail/v4/forwardings/forwarding"));
}

#[test]
fn forwardings_both_ways_are_read() {
    let server = serve(|path, _| {
        Some(match path.split('?').next().unwrap_or_default() {
            "/mail/v4/forwardings/outgoing" => (
                200,
                r#"{"Code":1000,"Total":1,"OutgoingAddressForwardings":[{"ID":"o","ForwardeeEmail":"to@example.com","State":1}]}"#,
            ),
            "/mail/v4/forwardings/incoming" => (
                200,
                r#"{"Code":1000,"Total":1,"IncomingAddressForwardings":[{"ID":"i","ForwarderEmail":"from@example.com","State":3}]}"#,
            ),
            _ => (500, ""),
        })
    });
    let service = signed_in_at(&server.base);
    let found = finishes(async move { service.forwardings().await }).unwrap();
    let read: Vec<(&str, &str, bool)> =
        found.iter().map(|one| (one.id.as_str(), one.address.as_str(), one.outgoing)).collect();
    assert_eq!(read, [("o", "to@example.com", true), ("i", "from@example.com", false)]);
}

#[test]
fn each_key_is_named_by_its_own_address() {
    let server = serve(|_, _| Some((500, "")));
    let service = signed_in_at(&server.base);
    crate::crypto::tests::unlock_example(&*service.crypto);
    service.addresses.write().extend([
        super::super::Address {
            id: "another".into(),
            email: "other@proton.me".into(),
            display_name: String::new(),
            signature: String::new(),
            can_send: true,
        },
        super::super::Address {
            id: crate::crypto::tests::ADDRESS.into(),
            email: "user@proton.me".into(),
            display_name: String::new(),
            signature: String::new(),
            can_send: true,
        },
    ]);
    let keys = service.keys();
    let addresses: Vec<&str> = keys.iter().map(|key| key.address.as_str()).collect();
    assert_eq!(addresses, ["", "user@proton.me"], "the account's key first, then each address's");
    assert!(keys.iter().all(|key| key.fingerprint.len() >= 40), "{keys:?}");
}
