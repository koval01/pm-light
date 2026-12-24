use super::{CLOCKS_APART, MOST};
use crate::{
    model::{Arrived, NewMail},
    service::{
        Service,
        tests::{Memory, runtime, sign_in_as},
    },
    test_server::{Server, serve},
};
use std::sync::{Arc, OnceLock};

const SINCE: u64 = 1_000_000;

fn letter(name: &str, subject: &str, time: u64, unread: u8) -> String {
    let sender = serde_json::json!({ "Name": name, "Address": "ann@example.com" });
    serde_json::json!({ "ID": subject, "Subject": subject, "Sender": sender, "Time": time, "Unread": unread })
        .to_string()
}

/// An account at a server whose inbox holds `letters`, the newest first.
fn inbox(letters: &[String]) -> (Arc<Service>, Server) {
    let page = format!(r#"{{"Code":1000,"Messages":[{}]}}"#, letters.join(","));
    let server = serve(move |_, _| Some((200, page.clone())));
    let service = Service::new(&server.base, Arc::new(Memory::default()), Box::new(|_| {})).unwrap();
    sign_in_as(&service, "a@proton.me");
    (service, server)
}

fn told(service: &Service, count: u64) -> Vec<Arrived> {
    runtime().block_on(service.arrivals(NewMail { count, since: SINCE })).unwrap()
}

fn arrived(sender: &str, subject: &str) -> Arrived {
    Arrived { sender: sender.to_string(), subject: subject.to_string() }
}

#[test]
fn new_mail_is_named_from_the_oldest_on() {
    let (service, server) = inbox(&[letter("Ann", "Second", SINCE + 9, 1), letter("", "First", SINCE + 1, 1)]);
    assert_eq!(told(&service, 2), [arrived("ann@example.com", "First"), arrived("Ann", "Second")]);
    let asked = server.seen.lock().clone();
    assert_eq!(asked.len(), 1, "{asked:?}");
    let asked = asked.first().unwrap();
    for part in ["/mail/v4/messages?", "LabelID=0", "PageSize=2", "Unread=1", "Sort=Time", "Desc=1"] {
        assert!(asked.contains(part), "{asked} without {part}");
    }
}

#[test]
fn an_account_beside_is_asked_without_its_keys() {
    let (service, _server) = inbox(&[letter("Ann", "Hello", SINCE, 1)]);
    service.rest();
    assert!(service.is_resting());
    assert_eq!(told(&service, 1), [arrived("Ann", "Hello")]);
}

#[test]
fn older_mail_marked_unread_elsewhere_is_not_told_of_as_new() {
    let (service, _server) = inbox(&[letter("Ann", "Old", SINCE - CLOCKS_APART - 1, 1)]);
    assert_eq!(told(&service, 1), []);
    // The clocks differ a little.
    let (service, _server) = inbox(&[letter("Ann", "New", SINCE - CLOCKS_APART, 1)]);
    assert_eq!(told(&service, 1), [arrived("Ann", "New")]);
    // One came and one was marked: which is which is not said.
    let (service, _server) = inbox(&[letter("Ann", "New", SINCE, 1), letter("Ann", "Old", 5, 1)]);
    assert_eq!(told(&service, 2), []);
}

#[test]
fn mail_read_meanwhile_is_not_named() {
    let (service, _server) = inbox(&[letter("Ann", "Read", SINCE, 0)]);
    assert_eq!(told(&service, 1), []);
}

#[test]
fn too_much_mail_at_once_is_not_asked_about() {
    let (service, server) = inbox(&[]);
    assert_eq!(told(&service, 0), []);
    assert_eq!(told(&service, MOST + 1), []);
    assert!(server.seen.lock().is_empty());
    let letters: Vec<String> = (0..MOST).map(|at| letter("Ann", "One of them", SINCE + at, 1)).collect();
    let (service, _server) = inbox(&letters);
    assert_eq!(told(&service, MOST).len(), letters.len());
}

#[test]
fn what_a_stranger_wrote_is_one_short_line() {
    let name = "Bank\u{202e}\n support";
    let (service, _server) = inbox(&[letter(name, &"long ".repeat(4000), SINCE, 1)]);
    let named = told(&service, 1);
    let one = named.first().unwrap();
    assert_eq!(one.sender, "Bank support");
    assert!(one.subject.chars().count() <= super::SUBJECT_CHARS, "{}", one.subject.len());
    assert!(one.subject.ends_with('\u{2026}'));
    let (service, _server) = inbox(&[letter(&"n".repeat(4000), "", SINCE, 1)]);
    let named = told(&service, 1);
    let one = named.first().unwrap();
    assert!(one.sender.chars().count() <= super::SENDER_CHARS && one.subject.is_empty());
}

#[test]
fn an_account_locked_meanwhile_names_nothing() {
    let started: Arc<OnceLock<Arc<Service>>> = Arc::default();
    let known = started.clone();
    let server = serve(move |_, _| {
        known.get().unwrap().client.drop_session();
        Some((200, format!(r#"{{"Code":1000,"Messages":[{}]}}"#, letter("Ann", "Hello", SINCE, 1))))
    });
    let service = Service::new(&server.base, Arc::new(Memory::default()), Box::new(|_| {})).unwrap();
    sign_in_as(&service, "a@proton.me");
    assert!(started.set(service.clone()).is_ok());
    assert_eq!(told(&service, 1), []);
}
