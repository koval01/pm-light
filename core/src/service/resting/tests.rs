use super::super::{
    AuthStep, Error, Service, Session, SessionStore, Zeroizing,
    saved::SavedSession,
    tests::{Memory, runtime, sign_in_as, tokens_of},
};
use crate::{crypto::tests::example_user, model::Count, test_server::serve};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use std::sync::{Arc, OnceLock};

const NOWHERE: &str = "http://127.0.0.1:9";

fn account(email: &str) -> (Arc<Service>, Arc<Memory>) {
    let store = Arc::new(Memory::default());
    let service = Service::new(NOWHERE, store.clone(), Box::new(|_| {})).unwrap();
    sign_in_as(&service, email);
    (service, store)
}

fn renewed(email: &str) -> Session {
    tokens_of(email, "newer")
}

#[test]
fn a_resting_account_keeps_its_tokens_and_lets_go_of_its_keys() {
    let (service, store) = account("a@proton.me");
    let kept = store.load();
    *service.last_counts.lock() = Some([("inbox".to_string(), Count { unread: 3, total: 9 })].into());
    service.rest();
    assert!(service.is_resting() && !service.is_signed_in());
    assert!(service.client.session().is_some());
    assert!(service.key_secret.lock().is_none() && service.addresses.read().is_empty());
    assert_eq!(service.who().unwrap().email, "a@proton.me");
    assert_eq!(service.unread(), Some(3));
    assert_eq!(store.load(), kept);
}

#[test]
fn new_tokens_of_a_resting_account_are_kept_with_the_rest_of_it() {
    let (service, store) = account("a@proton.me");
    service.rest();
    service.client.set_session(Some(renewed("a@proton.me")));
    let saved = service.read_saved().unwrap();
    assert_eq!(saved.session.access_token, "newer");
    assert_eq!(saved.who.unwrap().email, "a@proton.me");
    assert!(!saved.key_secret.is_empty());
    assert!(store.load().unwrap().contains("newer"));
}

#[test]
fn new_tokens_of_a_resting_account_stay_sealed() {
    let (service, store) = account("a@proton.me");
    runtime().block_on(service.set_app_password("1234")).unwrap();
    service.rest();
    service.client.set_session(Some(renewed("a@proton.me")));
    assert!(!store.load().unwrap().contains("newer"));
    assert_eq!(service.read_saved().unwrap().session.access_token, "newer");
}

#[test]
fn a_locked_resting_account_keeps_no_new_tokens() {
    let (service, store) = account("a@proton.me");
    runtime().block_on(service.set_app_password("1234")).unwrap();
    service.rest();
    assert!(service.lock_now());
    let kept = store.load();
    service.persist(&tokens_of("a@proton.me", "newer"));
    assert_eq!(store.load(), kept);
    assert!(service.client.session().is_none() && !service.is_resting());
    assert_eq!(service.who(), None);
}

#[test]
fn an_account_rests_beside_the_open_one_after_a_start() {
    let (open, _) = account("a@proton.me");
    let (_, store) = account("b@proton.me");
    let beside = Service::new(NOWHERE, store, Box::new(|_| {})).unwrap();
    assert!(!beside.is_resting());
    assert!(beside.rest_beside(&open));
    assert!(beside.is_resting());
    assert_eq!(beside.who().unwrap().email, "b@proton.me");
    assert!(beside.client.session() == Some(tokens_of("b@proton.me", "access")));
}

#[test]
fn one_password_opens_what_is_kept_for_every_account() {
    let runtime = runtime();
    let (open, _) = account("a@proton.me");
    let (beside, store) = account("b@proton.me");
    beside.rest();
    runtime.block_on(open.set_app_password("1234")).unwrap();
    assert!(beside.follow_lock_of(&open));
    assert!(!store.load().unwrap().contains("refresh of"), "a resting account was left unsealed");

    let started = Service::new(NOWHERE, store.clone(), Box::new(|_| {})).unwrap();
    assert!(matches!(runtime.block_on(started.unlock_app("0000")), Err(Error::WrongPassword)));
    // Opened, and only the network is missing.
    assert!(matches!(runtime.block_on(started.unlock_app("1234")), Err(Error::Network(_))));

    runtime.block_on(open.remove_app_password("1234")).unwrap();
    assert!(beside.follow_lock_of(&open));
    assert!(store.load().unwrap().contains("refresh of b@proton.me"));
}

#[test]
fn what_another_password_sealed_is_left_as_it_is() {
    let runtime = runtime();
    let (open, _) = account("a@proton.me");
    let (other, store) = account("b@proton.me");
    runtime.block_on(open.set_app_password("1234")).unwrap();
    runtime.block_on(other.set_app_password("5678")).unwrap();
    let kept = store.load();
    let started = Service::new(NOWHERE, store.clone(), Box::new(|_| {})).unwrap();
    assert!(!started.rest_beside(&open) && !started.follow_lock_of(&open));
    assert!(started.lock_key().is_none() && !started.is_resting());
    assert_eq!(store.load(), kept);
}

#[test]
fn an_account_that_ended_while_resting_leaves_nothing() {
    let (service, store) = account("a@proton.me");
    service.rest();
    service.client.set_session(None);
    assert!(store.load().is_none());
    assert!(!service.is_resting() && service.who().is_none());
}

#[test]
fn a_sign_in_given_up_keeps_nothing_that_comes_later() {
    let store = Arc::new(Memory::default());
    let service = Service::new(NOWHERE, store.clone(), Box::new(|_| {})).unwrap();
    service.give_up();
    sign_in_as(&service, "a@proton.me");
    assert!(store.load().is_none());
}

#[test]
fn a_name_too_long_for_windows_gives_way_to_the_session() {
    let (service, store) = account("a@proton.me");
    for address in service.addresses.write().iter_mut() {
        address.display_name = "n".repeat(crate::WINDOWS_CREDENTIAL_BYTES / 2);
    }
    service.client.set_session(Some(renewed("a@proton.me")));
    let kept = store.load().unwrap();
    assert!(kept.encode_utf16().count() * 2 <= crate::WINDOWS_CREDENTIAL_BYTES);
    let saved = service.read_saved().unwrap();
    assert_eq!((saved.session.access_token.as_str(), saved.who), ("newer", None));
}

#[test]
fn a_session_kept_before_there_were_names_still_opens() {
    let (service, store) = account("a@proton.me");
    let mut old: serde_json::Value = serde_json::from_str(&store.load().unwrap()).unwrap();
    old.as_object_mut().unwrap().remove("who").unwrap();
    store.save(&Zeroizing::new(old.to_string()));
    let saved = service.read_saved().unwrap();
    assert_eq!((saved.session.access_token.as_str(), saved.who), ("access", None));
}

#[test]
fn whoever_signs_in_next_finds_no_lists_or_categories_of_the_one_before() {
    let (service, _) = account("a@proton.me");
    service.list_read("inbox", service.client.changes_asked());
    service.categories.write().chosen = true;
    assert!(service.list_stands("inbox"));
    service.client.set_session(None);
    assert!(!service.list_stands("inbox"));
    assert_eq!(*service.categories.read(), crate::categories::Categories::default());
}

#[test]
fn with_nothing_open_new_tokens_are_not_kept() {
    let (_, store) = account("a@proton.me");
    let kept = store.load();
    let started = Service::new(NOWHERE, store.clone(), Box::new(|_| {})).unwrap();
    started.persist(&renewed("a@proton.me"));
    assert_eq!(store.load(), kept);
}

/// A start of an account Proton answers for, with what is kept for it. While Proton answers, `meanwhile` happens.
fn started_while(meanwhile: fn(&Service)) -> Arc<Service> {
    let (user, secret) = example_user();
    let started: Arc<OnceLock<Arc<Service>>> = Arc::default();
    let known = started.clone();
    let server = serve(move |path, _| {
        if path != "/core/v4/users" {
            return Some((200, r#"{"Code":1000,"Addresses":[]}"#.to_string()));
        }
        meanwhile(known.get().unwrap());
        Some((200, user.clone()))
    });
    let service = Service::new(&server.base, Arc::new(Memory::default()), Box::new(|_| {})).unwrap();
    service.write_saved(SavedSession {
        session: tokens_of("a@proton.me", "access"),
        key_secret: Zeroizing::new(STANDARD.encode(secret)),
        store_key: Some(Zeroizing::new(STANDARD.encode([7; crate::mail_store::KEY_BYTES]))),
        who: None,
    });
    assert!(started.set(service.clone()).is_ok());
    service
}

#[test]
fn an_account_left_alone_while_it_opens_is_open() {
    let service = started_while(|_| {});
    assert_eq!(runtime().block_on(service.restore()).unwrap(), AuthStep::Ready);
    assert!(service.is_signed_in() && !service.is_resting());
    assert!(service.store_key.lock().as_ref().is_some_and(|key| **key == [7; crate::mail_store::KEY_BYTES]));
}

#[test]
fn an_account_left_for_another_while_it_opens_rests() {
    let service = started_while(Service::rest);
    assert!(matches!(runtime().block_on(service.restore()), Err(Error::Cancelled)));
    assert!(service.is_resting() && !service.is_signed_in());
    assert!(service.key_secret.lock().is_none() && service.store_key.lock().is_none());
    let saved = service.read_saved().unwrap();
    assert!(saved.session == tokens_of("a@proton.me", "access"));
    let store_key = STANDARD.encode([7; crate::mail_store::KEY_BYTES]);
    assert_eq!(saved.store_key.as_deref(), Some(&store_key), "the mail kept on disk can no longer be opened");
}
