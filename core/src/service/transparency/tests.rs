use super::super::tests::{mailbox_at, runtime};
use super::*;
use crate::{
    crypto::theirs::tests as their_keys,
    test_server::{Server, serve},
    transparency::{
        logs::tests::logs,
        tests::{THEN, epoch_as_sent, root},
    },
};
use serde_json::{Value, json};
use std::sync::Arc;

const ALICE: &str = include_str!("../../crypto/pgp_letters/sender-ecc.pub.asc");
const KEYS: &str = "/core/v4/keys/all?InternalOnly=1&Email=alice%40example.org";
const LISTED: &str = "/kt/v1/epochs/7/proof?Identifier=alice%40example.org&Revision=1";
const NEXT: &str = "/kt/v1/epochs/7/proof?Identifier=alice%40example.org&Revision=2";

/// A proof that is read and is not for the place of any name, or one that is not even read.
fn proof(readable: bool) -> (u16, Value) {
    let verifier = if readable { "00".repeat(80) } else { "no proof".into() };
    (200, json!({"Code": 1000, "Proof": {"Type": 1, "Neighbors": vec![Value::Null; 256], "Verifier": verifier}}))
}

fn alices(change: impl Fn(&mut Value)) -> (u16, Value) {
    let mut answer = their_keys::answer(&[(3, ALICE)], true);
    change(&mut answer["Address"]);
    (200, answer)
}

fn nobody() -> (u16, Value) {
    (200, their_keys::answer(&[], true))
}

fn refusal(status: u16, code: i64) -> (u16, Value) {
    (status, json!({"Code": code, "Error": "no"}))
}

/// A Proton that answers these paths, and refuses every other.
fn proton(answers: Vec<(&'static str, (u16, Value))>) -> Server {
    serve(move |path, _| {
        let found = answers.iter().find(|(known, _)| *known == path).map(|(_, answer)| answer.clone());
        let (status, body) = found.unwrap_or_else(|| refusal(404, 2501));
        Some((status, body.to_string()))
    })
}

fn kept(id: u32, read: u64) -> Tree {
    Tree { id, root: root(), read }
}

/// What is said of Alice by an app that has read tree 7 already, and every path it asked for.
fn standing(server: &Server) -> (Result<Option<Verdict>>, Vec<String>) {
    let working = runtime();
    let _inside = working.enter();
    let (service, _) = mailbox_at(&server.base);
    working.block_on(async { *service.tree.lock().await = Some(kept(7, now_seconds())) });
    let standing = working.block_on(service.standing_of("alice@example.org"));
    let mut asked: Vec<_> = server.seen.lock().iter().filter(|path| path.contains("/k")).cloned().collect();
    asked.sort();
    (standing, asked)
}

#[test]
fn each_proof_is_held_against_its_own_list() {
    let server = proton(vec![(KEYS, alices(|_| ())), (LISTED, proof(true)), (NEXT, proof(false))]);
    let (found, asked) = standing(&server);
    assert_eq!(found.unwrap(), Some(Verdict::Failed(Fault::Place)));
    assert_eq!(asked, [KEYS, LISTED, NEXT]);
    let server = proton(vec![(KEYS, alices(|_| ())), (LISTED, proof(false)), (NEXT, proof(true))]);
    assert_eq!(standing(&server).0.unwrap(), Some(Verdict::Failed(Fault::Unreadable)));
}

#[test]
fn someone_without_keys_has_to_be_missing_from_the_tree() {
    let server = proton(vec![(KEYS, nobody()), (LISTED, proof(true))]);
    let (found, asked) = standing(&server);
    assert_eq!(found.unwrap(), Some(Verdict::Failed(Fault::Place)));
    assert_eq!(asked, [KEYS, LISTED], "one proof says that there never was a list");
}

#[test]
fn a_domain_is_asked_about_by_its_own_name() {
    let working = runtime();
    let _inside = working.enter();
    let domain = "/kt/v1/epochs/7/proof?Identifier=%40example.org&Revision=1";
    let server = proton(vec![(domain, proof(true))]);
    let (service, _) = mailbox_at(&server.base);
    working.block_on(async { *service.tree.lock().await = Some(kept(7, now_seconds())) });
    let signed = Signed { of_domain: true, agrees: true, ..Signed::default() };
    let held = working.block_on(service.hold(&signed, "Alice+x@Example.org"));
    assert!(matches!(held, Err(Halt::Fault(Fault::Place))), "{held:?}");
}

#[test]
fn nothing_is_asked_where_the_answer_is_known() {
    let recent = |address: &mut Value| {
        address["SignedKeyList"]["MinEpochID"] = Value::Null;
        address["SignedKeyList"]["ExpectedMinEpochID"] = json!(9);
    };
    // An account under an address elsewhere, its keys not for mail: its list is not what a letter would rest on.
    let mut elsewhere = their_keys::answer(&[(7, ALICE)], false);
    recent(&mut elsewhere["Address"]);
    let false_keys = alices(|address| address["SignedKeyList"]["Data"] = json!("[]"));
    for (answer, expected) in [
        (alices(recent), Some(Verdict::Recent)),
        ((200, elsewhere), Some(Verdict::Unproven)),
        (false_keys, Some(Verdict::Failed(Fault::Keys))),
        (refusal(422, 33103), None),
    ] {
        let (found, asked) = standing(&proton(vec![(KEYS, answer)]));
        assert_eq!((found.unwrap(), asked), (expected, vec![KEYS.to_string()]));
    }
}

/// Keys must not be called false because Proton did not answer.
#[test]
fn what_could_not_be_asked_is_no_verdict() {
    for answers in [
        vec![],
        vec![(KEYS, alices(|_| ()))],
        vec![(KEYS, alices(|_| ())), (LISTED, proof(true))],
        vec![(KEYS, alices(|_| ())), (LISTED, (200, json!({"Code": 1000}))), (NEXT, proof(true))],
    ] {
        assert!(standing(&proton(answers)).0.is_err());
    }
}

#[test]
fn an_old_list_of_logs_is_no_verdict_on_the_keys() {
    assert!(matches!(Halt::from(Fault::OldLogs), Halt::Unknown(_)));
    assert!(matches!(Halt::from(Fault::Logs), Halt::Fault(Fault::Logs)));
}

#[test]
fn a_tree_too_old_to_be_asked_about_is_read_anew() {
    let old = vec![(KEYS, alices(|_| ())), (LISTED, refusal(422, 2001)), (NEXT, refusal(422, 2001))];
    let (found, asked) = standing(&proton(old));
    assert!(found.is_err(), "there is no other tree here");
    assert!(asked.iter().any(|path| path == "/kt/epochs"), "{asked:?}");
}

/// A tree older than the list could only say that the list is not there, which would make true keys look false.
#[test]
fn a_tree_older_than_the_list_is_not_asked() {
    let since = |epoch: u32| alices(move |address| address["SignedKeyList"]["MinEpochID"] = json!(epoch));
    let asked_of = |epoch| standing(&proton(vec![(KEYS, since(epoch)), (LISTED, proof(true)), (NEXT, proof(true))]));
    let (found, asked) = asked_of(8);
    assert!(found.is_err(), "no verdict on the keys");
    assert_eq!(asked, [KEYS, "/kt/epochs"]);
    let (found, asked) = asked_of(7);
    assert_eq!(found.unwrap(), Some(Verdict::Failed(Fault::Place)));
    assert_eq!(asked, [KEYS, LISTED, NEXT]);
}

/// The newer tree is there by the time the older one is refused, as when another check has just read it.
#[test]
fn after_a_refusal_both_proofs_come_from_the_newer_tree() {
    const NEWER: [&str; 2] = [
        "/kt/v1/epochs/8/proof?Identifier=alice%40example.org&Revision=1",
        "/kt/v1/epochs/8/proof?Identifier=alice%40example.org&Revision=2",
    ];
    let working = runtime();
    let _inside = working.enter();
    let asking = Arc::new(std::sync::OnceLock::<Arc<Service>>::new());
    let known = asking.clone();
    let server = serve(move |path, _| {
        let (status, body) = match path {
            KEYS => alices(|_| ()),
            LISTED | NEXT => {
                *known.get().unwrap().tree.blocking_lock() = Some(kept(8, now_seconds()));
                refusal(422, 2001)
            }
            _ if NEWER.contains(&path) => proof(true),
            _ => refusal(404, 2501),
        };
        Some((status, body.to_string()))
    });
    let (service, _) = mailbox_at(&server.base);
    working.block_on(async { *service.tree.lock().await = Some(kept(7, now_seconds())) });
    assert!(asking.set(service.clone()).is_ok());
    let standing = working.block_on(service.standing_of("alice@example.org"));
    assert_eq!(standing.unwrap(), Some(Verdict::Failed(Fault::Place)), "the proofs were read");
    let asked = server.seen.lock().clone();
    assert!(NEWER.iter().all(|path| asked.iter().any(|seen| seen == path)), "{asked:?}");
}

/// Whether the tree kept is still good: when it is not, this Proton names none, and that is an error.
fn still_kept(tree: Tree, least: u32) -> bool {
    let working = runtime();
    let _inside = working.enter();
    let server = proton(vec![("/kt/epochs", (200, json!({"Code": 1000, "Epochs": []})))]);
    let (service, _): (Arc<Service>, _) = mailbox_at(&server.base);
    working.block_on(async {
        *service.tree.lock().await = Some(tree);
        service.tree(least).await.is_ok_and(|found| found.id == tree.id)
    })
}

#[test]
fn a_tree_is_kept_for_two_hours() {
    let now = now_seconds();
    assert!(still_kept(kept(7, now), 0));
    assert!(still_kept(kept(7, now), 7));
    assert!(!still_kept(kept(7, now), 8), "it is older than what it has to show");
    assert!(still_kept(kept(7, now - 7_100), 0));
    assert!(!still_kept(kept(7, now - 7_200), 0));
    assert!(!still_kept(kept(7, now + KEPT + 60), 0), "the clock was set back");
}

#[test]
fn the_first_tree_named_is_the_newest() {
    let working = runtime();
    let _inside = working.enter();
    let mut older = epoch_as_sent();
    older["EpochID"] = json!(1508);
    let answer = json!({"Code": 1000, "Epochs": [epoch_as_sent(), older]});
    let server = proton(vec![("/kt/epochs", (200, answer))]);
    let (service, _) = mailbox_at(&server.base);
    let read = |least, now| working.block_on(service.newest_tree(least, now, &logs()));
    let tree = read(1509, THEN + 3600).unwrap();
    assert_eq!((tree.id, tree.read, tree.root.issued), (1509, THEN + 3600, root().issued));
    assert!(matches!(read(0, THEN + 4 * 86_400), Err(Halt::Fault(Fault::Old))));
    assert!(matches!(read(1510, THEN + 3600), Err(Halt::Unknown(_))), "an older tree says nothing of a newer list");
}
