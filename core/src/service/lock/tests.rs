use crate::{
    error::Error,
    service::{
        Service,
        tests::{Memory, finishes, runtime, signed_in, signed_in_at, signed_in_offline},
    },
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

/// The password changes, and the lock comes while the new key is still being worked out: the lock wins.
#[test]
fn a_password_set_as_the_app_locks_puts_no_key_back() {
    let (service, _) = signed_in();
    // One worker, kept busy: however fast the machine is, the new key is not ready before the lock.
    let working = tokio::runtime::Builder::new_multi_thread().max_blocking_threads(1).enable_all().build().unwrap();
    working.block_on(async {
        service.set_app_password("1234").await.unwrap();
        let (locked, wait) = std::sync::mpsc::channel::<()>();
        tokio::task::spawn_blocking(move || wait.recv());
        let mut change = Box::pin(service.set_app_password("5678"));
        assert!(futures::poll!(change.as_mut()).is_pending());
        assert!(service.lock_now());
        locked.send(()).unwrap();
        assert!(matches!(change.await, Err(Error::Cancelled)));
        assert!(service.lock_key().is_none(), "a locked app holds a key");
        assert!(service.check_password("1234").await.is_ok());
        assert!(service.check_password("5678").await.is_err());
    });
}

#[test]
fn a_renewed_mail_key_leaves_no_mail_under_the_former() {
    let dir = std::env::temp_dir().join(format!("pm-light-renewed-{}", std::process::id()));
    let (service, _) = signed_in();
    runtime().block_on(async {
        service.set_app_password("1234").await.unwrap();
        service.use_mail_dir(Some(dir.clone()), None);
        service.store().unwrap().put("mail", "one", &"words");
        let former = service.store_key.lock().clone().unwrap();
        service.renew_mail_key();
        let kept = service.read_saved().unwrap().store_key.unwrap();
        assert_ne!(service.store_key.lock().clone().unwrap(), former);
        assert_eq!(super::super::saved::store_key(&kept), service.store_key.lock().clone(), "the new key is not kept");
        let old = crate::mail_store::MailStore::open(&dir, &former).unwrap();
        assert_eq!(old.get::<String>("mail", "one"), None);
        service.store().unwrap().put("mail", "two", &"words");
        assert_eq!(service.store().unwrap().get::<String>("mail", "two").as_deref(), Some("words"));
    });
    crate::mail_store::erase(&dir);
}

/// An account resting beside the one on screen: its keys are not open, and what is kept of it has the former key.
#[test]
fn a_resting_account_keeps_no_former_mail_key() {
    let dir = std::env::temp_dir().join(format!("pm-light-resting-{}", std::process::id()));
    let (service, _) = signed_in();
    let working = runtime();
    let _inside = working.enter();
    working.block_on(service.set_app_password("1234")).unwrap();
    service.use_mail_dir(Some(dir.clone()), None);
    service.store().unwrap().put("mail", "one", &"words");
    service.persist(&service.client.session().unwrap());
    assert!(service.read_saved().unwrap().store_key.is_some());
    *service.key_secret.lock() = None;
    service.renew_mail_key();
    let saved = service.read_saved().unwrap();
    assert!(saved.store_key.is_none(), "the former key is still kept");
    assert!(!saved.key_secret.is_empty() && !dir.exists());
}
