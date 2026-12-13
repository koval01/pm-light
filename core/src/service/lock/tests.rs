use crate::service::{
    Service,
    tests::{Memory, finishes, runtime, signed_in, signed_in_at, signed_in_offline},
};

#[test]
fn the_lock_is_on_only_while_an_app_password_seals_the_session() {
    let (service, _) = signed_in();
    service.persist(&service.client.session().unwrap());
    assert!(!service.app_lock_enabled(), "a session saved in the clear was taken for a sealed one");
    assert!(service.lock_key().is_none());
    runtime().block_on(service.set_app_password("1234")).unwrap();
    assert!(service.app_lock_enabled());
    assert!(service.lock_key().is_some());
}

#[test]
fn signed_in_needs_both_the_session_and_the_key() {
    let (service, _) = signed_in();
    assert!(service.is_signed_in());
    *service.key_secret.lock() = None;
    assert!(!service.is_signed_in(), "a session without its key");
    let (service, _) = signed_in();
    service.client.set_session(None);
    assert!(!service.is_signed_in(), "a key without its session");
}

#[test]
fn locking_signs_the_window_out_until_the_password_is_typed() {
    let (service, _) = signed_in();
    runtime().block_on(service.set_app_password("1234")).unwrap();
    assert!(service.lock_now());
    assert!(!service.is_signed_in() && service.lock_key().is_none());
}

#[test]
fn with_the_refresh_forbidden_a_refused_token_is_not_renewed() {
    for forbidden in [false, true] {
        let server = crate::test_server::serve(|_, _| Some((401, r#"{"Code":401,"Error":"Invalid access token"}"#)));
        let service = signed_in_at(&server.base);
        if forbidden {
            service.forbid_token_refresh();
        }
        let _ = finishes(async move { service.account().await });
        let renewed = server.seen.lock().iter().any(|path| path.starts_with("/auth/v4/refresh"));
        assert_eq!(renewed, !forbidden, "forbidden: {forbidden}");
    }
}

#[test]
fn a_proton_that_answers_has_a_time_and_one_that_does_not_has_none() {
    let server = crate::test_server::serve(|_, _| Some((200, r#"{"Code":1000}"#)));
    let service = signed_in_offline(&server.base);
    let latency = finishes(async move { service.latency().await });
    assert!(latency.proton.is_some());
    assert_eq!(latency.dns, None, "a DNS server that is not there was timed");
    let silent = signed_in_offline("http://127.0.0.1:9");
    assert_eq!(finishes(async move { silent.latency().await }).proton, None);
}

#[test]
fn a_dns_that_does_not_answer_is_said_not_to() {
    let undecided = Service::undecided("http://127.0.0.1:9", std::sync::Arc::new(Memory::default()), Box::new(|_| {}));
    assert!(
        finishes({
            let service = undecided.clone();
            async move { service.ask_dns().await }
        })
        .is_err(),
        "with no way chosen"
    );
    let silent = crate::dns::server::Own::Plain("127.0.0.1:9".parse().unwrap());
    undecided.choose_way(&crate::client::Way::Direct(crate::dns::server::Server::Own(silent))).unwrap();
    assert!(finishes(async move { undecided.ask_dns().await }).is_err(), "with a server that is not there");
}

/// CI renews its own session through the service: the new tokens are asked for and taken up, and a borrower that may
/// not refresh asks for nothing.
#[test]
fn a_renewal_asked_of_the_service_takes_up_new_tokens() {
    const NEW_TOKENS: &str = r#"{"Code":1000,"AccessToken":"renewed-access","RefreshToken":"renewed-refresh"}"#;
    for forbidden in [false, true] {
        let server = crate::test_server::serve(|_, _| Some((200, NEW_TOKENS)));
        let service = signed_in_at(&server.base);
        if forbidden {
            service.forbid_token_refresh();
        }
        let renewing = service.clone();
        let renewed = finishes(async move { renewing.renew_session().await });
        assert_eq!(renewed.is_ok(), !forbidden, "forbidden: {forbidden}");
        let asked = server.seen.lock().iter().any(|path| path.starts_with("/auth/v4/refresh"));
        assert_eq!(asked, !forbidden, "forbidden: {forbidden}");
        let token = service.client.session().map(|session| session.access_token.clone());
        assert_eq!(token.as_deref() == Some("renewed-access"), !forbidden, "forbidden: {forbidden}");
    }
}
