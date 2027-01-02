use super::super::{
    AuthStep, Error, LockState, Service, Session, SessionStore, Zeroizing,
    mailbox::counting::Counted,
    now_seconds,
    saved::{SavedSession, Who},
    tests::{Memory, runtime, sign_in_as, tokens_of},
};
use crate::{
    accounts::{Accounts, Keeper, Known},
    crypto::tests::example_user,
    model::{Count, NewMail},
    test_server::serve,
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use std::sync::{Arc, OnceLock};

const NOWHERE: &str = "http://127.0.0.1:9";

fn account(email: &str) -> (Arc<Service>, Arc<Memory>) {
    let store = Arc::new(Memory::default());
    let service = Service::new(NOWHERE, store.clone(), Box::new(|_| {})).unwrap();
    sign_in_as(&service, email);
    (service, store)
}

fn counted_unread(unread: u64) -> Counted {
    Counted { counts: [("inbox".to_string(), Count { unread, total: 200 })].into(), at: 0 }
}

fn renewed(email: &str) -> Session {
    tokens_of(email, "newer")
}

#[test]
fn a_resting_account_keeps_its_tokens_and_lets_go_of_its_keys() {
    let (service, store) = account("a@proton.me");
    let kept = store.load();
    *service.last_counts.lock() = Some(counted_unread(3));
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

/// The system's store may refuse for a moment, which looks as if nothing were kept.
#[test]
fn a_resting_account_whose_store_does_not_answer_keeps_the_lock_it_is_sealed_with() {
    let (beside, store) = account("a@proton.me");
    runtime().block_on(beside.set_app_password("1234")).unwrap();
    beside.rest();
    let (open, _) = account("b@proton.me");
    let lock = runtime().block_on(open.set_app_password("5678")).unwrap();
    let kept = store.load().unwrap();
    store.clear();
    assert!(!beside.follow_lock(&lock));
    store.save(&kept);
    beside.client.set_session(Some(renewed("a@proton.me")));
    assert_eq!(beside.read_saved().unwrap().session.access_token, "newer");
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
    let lock = runtime.block_on(open.set_app_password("1234")).unwrap();
    assert!(beside.follow_lock(&lock));
    assert!(!store.load().unwrap().contains("refresh of"), "a resting account was left unsealed");

    let started = Service::new(NOWHERE, store.clone(), Box::new(|_| {})).unwrap();
    assert!(matches!(runtime.block_on(started.unlock_app("0000")), Err(Error::WrongPassword)));
    // Opened, and only the network is missing.
    assert!(matches!(runtime.block_on(started.unlock_app("1234")), Err(Error::Network(_))));

    let none = runtime.block_on(open.remove_app_password("1234")).unwrap();
    assert!(beside.follow_lock(&none));
    assert!(store.load().unwrap().contains("refresh of b@proton.me"));
}

#[test]
fn what_another_password_sealed_is_left_as_it_is() {
    let runtime = runtime();
    let (open, _) = account("a@proton.me");
    let (other, store) = account("b@proton.me");
    let lock = runtime.block_on(open.set_app_password("1234")).unwrap();
    runtime.block_on(other.set_app_password("5678")).unwrap();
    let kept = store.load();
    let started = Service::new(NOWHERE, store.clone(), Box::new(|_| {})).unwrap();
    assert!(!started.rest_beside(&open) && !started.follow_lock(&lock));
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
fn started_while(meanwhile: fn(&Service)) -> (Arc<Service>, crate::test_server::Server) {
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
        who: Some(Who { name: "A name".into(), email: "a@proton.me".into() }),
    });
    assert!(started.set(service.clone()).is_ok());
    (service, server)
}

#[test]
fn an_account_left_alone_while_it_opens_is_open() {
    let (service, _server) = started_while(|_| {});
    assert_eq!(runtime().block_on(service.restore()).unwrap(), AuthStep::Ready);
    assert!(service.is_signed_in() && !service.is_resting());
    assert!(service.store_key.lock().as_ref().is_some_and(|key| **key == [7; crate::mail_store::KEY_BYTES]));
}

#[test]
fn an_account_left_for_another_while_it_opens_rests() {
    let (service, _server) = started_while(Service::rest);
    assert!(matches!(runtime().block_on(service.restore()), Err(Error::Cancelled)));
    assert!(service.is_resting() && !service.is_signed_in());
    assert!(service.key_secret.lock().is_none() && service.store_key.lock().is_none());
    assert!(service.crypto.key_fingerprints().is_empty(), "the keys came back after they were let go of");
    assert_eq!(service.who().unwrap().email, "a@proton.me");
    let saved = service.read_saved().unwrap();
    assert!(saved.session == tokens_of("a@proton.me", "access"));
    let store_key = STANDARD.encode([7; crate::mail_store::KEY_BYTES]);
    assert_eq!(saved.store_key.as_deref(), Some(&store_key), "the mail kept on disk can no longer be opened");
}

/// The key was put back in memory, and the mail's key with it, when the app was locked as it opened.
#[test]
fn an_app_locked_while_it_opens_stays_locked() {
    let (service, _server) = started_while(|service| assert!(service.lock_now()));
    let key = Zeroizing::new([1; crate::vault::KEY_BYTES]);
    *service.lock.lock() = LockState { key: Some(key), salt: vec![1; 16], change: 0 };
    service.write_saved(service.read_saved().unwrap());
    assert_eq!(runtime().block_on(service.reopen()), AuthStep::Locked);
    assert!(service.crypto.key_fingerprints().is_empty() && service.key_secret.lock().is_none());
    assert!(service.store_key.lock().is_none() && service.addresses.read().is_empty());
    assert!(service.client.session().is_none() && service.lock_key().is_none());
    assert!(service.app_lock_enabled(), "the session was kept unsealed");
}

/// Locked and opened again by the person, while the first opening is on its way still: it brings nothing of its own.
#[test]
fn an_opening_overtaken_by_a_lock_keeps_nothing_even_with_a_session_there() {
    let (service, store) = account("a@proton.me");
    let (user, secret) = example_user();
    let user: serde_json::Value = serde_json::from_str(&user).unwrap();
    let keys = serde_json::from_value(user["User"]["Keys"].clone()).unwrap();
    let (kept, since) = (store.load(), service.rest.since());
    service.wipe_memory();
    let opened = service.open(keys, vec![], Zeroizing::new(secret), Some(Zeroizing::new([7; 32])), since);
    assert!(matches!(runtime().block_on(opened), Err(Error::Cancelled)));
    assert!(service.key_secret.lock().is_none() && service.store_key.lock().is_none());
    assert!(service.crypto.key_fingerprints().is_empty());
    assert_eq!(store.load(), kept);
}

#[test]
fn an_opening_asks_for_the_user_once_and_a_later_reading_again() {
    let (service, server) = started_while(|_| {});
    let asked = || server.seen.lock().iter().filter(|path| *path == "/core/v4/users").count();
    runtime().block_on(async {
        service.restore().await.unwrap();
        service.read_categories().await;
        assert_eq!(asked(), 1, "the opening's answer was thrown away");
        service.read_categories().await;
    });
    assert_eq!(asked(), 2, "an old answer was taken for a new one");
}

const SETTINGS: &str = r#"{"Code":1000,"MailSettings":{"ViewMode":1}}"#;

fn counted(unread: usize) -> String {
    format!(r#"{{"Code":1000,"Counts":[{{"LabelID":"0","Total":90,"Unread":{unread}}}]}}"#)
}

/// An account resting beside another after a start, at a server that counts one more unread mail each time it is asked.
/// While it answers, `meanwhile` happens.
fn beside_while(meanwhile: fn(&Service)) -> (Arc<Service>, crate::test_server::Server) {
    let started: Arc<OnceLock<Arc<Service>>> = Arc::default();
    let known = started.clone();
    let server = serve(move |path, asked| {
        if path == "/mail/v4/settings" {
            return Some((200, SETTINGS.to_string()));
        }
        meanwhile(known.get().unwrap());
        Some((200, counted(asked)))
    });
    let store = Arc::new(Memory::default());
    let service = Service::new(&server.base, store, Box::new(|_| {})).unwrap();
    sign_in_as(&service, "b@proton.me");
    service.rest();
    assert!(started.set(service.clone()).is_ok());
    (service, server)
}

#[test]
fn an_account_beside_is_asked_for_its_counts_alone() {
    let (service, server) = beside_while(|_| {});
    let runtime = runtime();
    let started = now_seconds();
    let first = runtime.block_on(service.check_beside()).unwrap();
    assert_eq!(first, Some(NewMail::default()), "mail there before is not new");
    assert_eq!(service.unread(), Some(1));
    let asked = started..=now_seconds();
    let new = runtime.block_on(service.check_beside()).unwrap().unwrap();
    assert_eq!(new.count, 1);
    assert!(asked.contains(&new.since), "new is what came after the look before: {new:?}, {asked:?}");
    assert_eq!(service.unread(), Some(2));
    // Mail is grouped by messages in this account, which its settings say: they are read once.
    let asked = ["/mail/v4/settings", "/mail/v4/messages/count", "/mail/v4/messages/count"];
    assert_eq!(*server.seen.lock(), asked);
    assert!(service.is_resting() && service.addresses.read().is_empty());
}

#[test]
fn an_account_that_does_not_rest_is_not_asked() {
    let server = serve(|_, _| Some((200, counted(1))));
    let service = Service::new(&server.base, Arc::new(Memory::default()), Box::new(|_| {})).unwrap();
    let runtime = runtime();
    assert_eq!(runtime.block_on(service.check_beside()).unwrap(), None, "nobody is signed in");
    sign_in_as(&service, "a@proton.me");
    assert_eq!(runtime.block_on(service.check_beside()).unwrap(), None, "it is on screen, with a check of its own");
    assert!(server.seen.lock().is_empty());
}

#[test]
fn an_answer_for_an_account_let_go_of_meanwhile_is_dropped() {
    let (service, _server) = beside_while(Service::wipe_memory);
    assert_eq!(runtime().block_on(service.check_beside()).unwrap(), None);
    assert_eq!(service.unread(), None, "a locked account shows a count");
    // Opened and left again: the count is of the time before.
    let (service, _server) = beside_while(|service| {
        service.let_go();
        *service.last_counts.lock() = Some(counted_unread(7));
    });
    assert_eq!(runtime().block_on(service.check_beside()).unwrap(), None);
    assert_eq!(service.unread(), Some(7));
    // Opened, with a check of its own from now on, which announces what is new.
    let (service, _server) = beside_while(|service| sign_in_as(service, "b@proton.me"));
    assert_eq!(runtime().block_on(service.check_beside()).unwrap(), None);
    assert_eq!(service.unread(), None);
}

struct Three;

impl Keeper for Three {
    fn load(&self) -> crate::error::Result<Option<Known>> {
        let slot = |digit: &str| digit.repeat(16);
        Ok(Some(Known { open: slot("a"), beside: vec![slot("b"), slot("c"), slot("d")], pinned: vec![] }))
    }
    fn save(&self, _: &Known) {}
}

#[test]
fn the_unread_mail_beside_is_added_up_without_the_account_on_screen() {
    let make = |slot: &str| {
        let service = Service::new(NOWHERE, Arc::new(Memory::default()), Box::new(|_| {})).unwrap();
        let unread = match slot.chars().next() {
            Some('a') => Some(100),
            Some('b') => Some(3),
            Some('c') => Some(4),
            _ => None,
        };
        *service.last_counts.lock() = unread.map(counted_unread);
        service
    };
    assert_eq!(Accounts::new(Arc::new(Three), Box::new(make)).unread_beside(), 7);
}

#[test]
fn an_account_whose_settings_did_not_come_is_not_counted() {
    let server = serve(|_, _| Some((422, r#"{"Code":2000,"Error":"no"}"#)));
    let service = Service::new(&server.base, Arc::new(Memory::default()), Box::new(|_| {})).unwrap();
    sign_in_as(&service, "a@proton.me");
    service.rest();
    assert!(runtime().block_on(service.check_beside()).is_err());
    assert_eq!(*server.seen.lock(), ["/mail/v4/settings"]);
    assert_eq!(service.unread(), None);
}
