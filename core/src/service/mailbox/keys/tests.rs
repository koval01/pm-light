use super::super::super::tests::{mailbox_at, runtime};
use super::*;
use crate::{
    crypto::theirs::tests as their_keys,
    test_server::{Server, serve},
};
use parking_lot::Mutex;
use serde_json::json;

const ALICE: &str = include_str!("../../../crypto/pgp_letters/sender-ecc.pub.asc");
const ASKED: &str = "/core/v4/keys/all?InternalOnly=1&Email=alice%40example.org";

/// A Proton that gives these answers about Alice in turn, and the last of them from then on.
fn proton(mut answers: Vec<(u16, String)>) -> Server {
    answers.reverse();
    let left = Mutex::new(answers);
    serve(move |path, _| {
        if path != ASKED {
            return Some((200, json!({"Code": 1000}).to_string()));
        }
        let mut left = left.lock();
        if left.len() > 1 { left.pop() } else { left.last().cloned() }
    })
}

fn refusal(code: i64) -> (u16, String) {
    (422, json!({"Code": code, "Error": "no"}).to_string())
}

fn alices() -> (u16, String) {
    (200, their_keys::answer(&[(3, ALICE)], true).to_string())
}

fn times_asked(server: &Server) -> usize {
    server.seen.lock().iter().filter(|path| *path == ASKED).count()
}

/// Taken for someone elsewhere, a person gets their letter in the clear.
#[test]
fn only_a_domain_elsewhere_makes_a_refusal_someone_elsewhere() {
    let working = runtime();
    let _inside = working.enter();
    for code in [33101, 33102, 33104, 2000] {
        let server = proton(vec![refusal(code)]);
        let (service, _) = mailbox_at(&server.base);
        assert!(working.block_on(service.keys_of("alice@example.org", Purpose::Encrypting)).is_err(), "{code}");
    }
    let server = proton(vec![refusal(DOMAIN_ELSEWHERE)]);
    let (service, _) = mailbox_at(&server.base);
    let theirs = working.block_on(service.keys_of("alice@example.org", Purpose::Encrypting));
    assert!(matches!(theirs, Ok(Theirs::Outside)));
}

/// Remembered, one failure left every later letter of that sender unchecked until the app was started again.
#[test]
fn a_failed_lookup_is_not_remembered_and_keys_found_are() {
    let working = runtime();
    let _inside = working.enter();
    let server = proton(vec![refusal(2000), alices()]);
    let (service, _) = mailbox_at(&server.base);
    let asked = || working.block_on(service.sender_keys_of("alice@example.org"));
    assert!(asked().is_empty(), "nothing is known yet");
    assert_eq!(asked().len(), 1);
    assert_eq!(asked().len(), 1);
    assert_eq!(times_asked(&server), 2, "the keys found are kept");
}

#[test]
fn someone_elsewhere_is_asked_about_once() {
    let working = runtime();
    let _inside = working.enter();
    let server = proton(vec![refusal(DOMAIN_ELSEWHERE), alices()]);
    let (service, _) = mailbox_at(&server.base);
    for _ in 0..2 {
        assert!(working.block_on(service.sender_keys_of("alice@example.org")).is_empty());
    }
    assert_eq!(times_asked(&server), 1);
}
