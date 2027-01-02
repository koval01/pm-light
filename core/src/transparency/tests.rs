use super::*;
use crate::crypto::{theirs::Signed, vrf::tests::EXAMPLES};
use logs::tests::{logs, logs_of};
use serde_json::{Value, json};

/// When Proton had the certificate of its epoch 1509, in March 2024.
pub const THEN: u64 = 1_709_529_634;

pub fn epoch_as_sent() -> Value {
    json!({
        "EpochID": 1509,
        "TreeHash": "9b505c668eb5f8459b1684ee47b40e0983b5e79c86b5e345ff49ca386c785c4d",
        "ChainHash": "f4e392b65e2799b22a58cd1a9bc8c0e0dfaa69533e2b8aa1966615b4ecc46f20",
        "PrevChainHash": "40973613aeb28f356ebee187ceb5c2ec50c7e7e0c7778fe060a23102671e0230",
        "Certificate": include_str!("samples/epoch-1509.pem"),
        "CertificateIssuer": 0,
        "CertificateTime": THEN,
        "ClaimedTime": 1_709_529_655,
        "Domain": "keytransparency.ch",
        "StartEpochID": 993,
    })
}

fn epoch() -> Epoch {
    serde_json::from_value(epoch_as_sent()).unwrap()
}

/// The root of a tree of Proton's.
pub fn root() -> Root {
    epoch().check(THEN + 3600, &logs()).unwrap()
}

#[test]
fn an_epoch_of_protons_is_taken() {
    let root = epoch().check(THEN + 3600, &logs()).unwrap();
    assert_eq!(crate::hex(&root.hash), epoch().tree_hash);
    assert_eq!(root.issued, 1_709_526_053);
}

#[test]
fn an_epoch_is_not_judged_by_an_old_list_of_logs() {
    let now = THEN + 3600;
    assert!(epoch().check(now, &logs_of(now - 70 * 86_400)).is_ok());
    assert_eq!(epoch().check(now, &logs_of(now - 70 * 86_400 - 1)).unwrap_err(), Fault::OldLogs);
}

#[test]
fn a_root_outside_the_chain_is_refused() {
    let other = "00".repeat(32);
    for change in [
        Epoch { tree_hash: other.clone(), ..epoch() },
        Epoch { prev_chain_hash: other.clone(), ..epoch() },
        Epoch { chain_hash: other, ..epoch() },
    ] {
        assert_eq!(change.check(THEN + 3600, &logs()).unwrap_err(), Fault::Chain);
    }
}

#[test]
fn a_certificate_for_another_root_time_or_number_is_refused() {
    let tree = [1; 32];
    let chain = crate::hex(&sha256(&[&from_hex::<32>(&epoch().prev_chain_hash).unwrap(), &tree]));
    for change in [
        Epoch { tree_hash: crate::hex(&tree), chain_hash: chain, ..epoch() },
        Epoch { certificate_time: THEN + 1, ..epoch() },
        Epoch { id: 1510, ..epoch() },
    ] {
        assert_eq!(change.check(THEN + 3600, &logs()).unwrap_err(), Fault::Name);
    }
}

#[test]
fn a_hash_that_cannot_be_read_is_refused() {
    for bad in [String::new(), "0".repeat(63), "0".repeat(65), "g".repeat(64), "+f".repeat(32), "é".repeat(32)] {
        for change in [
            Epoch { tree_hash: bad.clone(), ..epoch() },
            Epoch { chain_hash: bad.clone(), ..epoch() },
            Epoch { prev_chain_hash: bad, ..epoch() },
        ] {
            assert_eq!(change.check(THEN + 3600, &logs()).unwrap_err(), Fault::Unreadable);
        }
    }
}

#[test]
fn hexadecimal_is_read_digit_by_digit() {
    assert_eq!(from_hex("00ff1aA2"), Some([0x00, 0xff, 0x1a, 0xa2]));
    assert_eq!(from_hex::<4>("00ff1a"), None);
}

/// A signed list with these parts changed.
fn listed(changes: &Value) -> Signed {
    let mut list = json!({
        "MinEpochID": 5, "MaxEpochID": 9, "ExpectedMinEpochID": null, "Data": "the list",
        "ObsolescenceToken": null, "Signature": "a signature", "Revision": 3,
    });
    for (name, value) in changes.as_object().unwrap() {
        list[name] = value.clone();
    }
    Signed { agrees: true, list: Some(serde_json::from_value(list).unwrap()), ..Signed::default() }
}

/// The needed in words: the numbers of the lists, what is claimed, and what follows from it.
fn in_words(signed: &Signed) -> String {
    needed(signed).map_or_else(|fault| format!("{fault:?}"), |needed| format!("{needed:?}"))
}

#[test]
fn a_signed_list_has_to_be_in_the_tree_as_the_newest() {
    assert_eq!(
        in_words(&listed(&json!({}))),
        "Place { revision: 3, next: 4, claim: Listed { list: \"the list\", since: 5 }, then: Proven }"
    );
    let given_up = json!({"Data": null, "Signature": null, "ObsolescenceToken": "00ff"});
    assert_eq!(
        in_words(&listed(&given_up)),
        "Place { revision: 3, next: 4, claim: GivenUp { token: \"00ff\", since: 5 }, then: Unproven }"
    );
    assert_eq!(in_words(&Signed { agrees: true, ..Signed::default() }), "Nothing");
}

#[test]
fn a_list_newer_than_the_trees_is_called_so() {
    for none in [Value::Null, json!(0)] {
        let promised = json!({"MinEpochID": none, "ExpectedMinEpochID": 10});
        assert_eq!(in_words(&listed(&promised)), "Later(Recent)");
        let given_up = json!({"MinEpochID": none, "ExpectedMinEpochID": 10, "Data": null, "ObsolescenceToken": "00"});
        assert_eq!(in_words(&listed(&given_up)), "Later(Unproven)");
    }
}

#[test]
fn a_list_that_is_not_whole_is_refused() {
    for changes in [
        json!({"Revision": 0}),
        json!({"Revision": u32::MAX}),
        json!({"Revision": u64::from(u32::MAX) + 2}),
        json!({"MinEpochID": u64::from(u32::MAX) + 6}),
        json!({"Data": null}),
        json!({"Signature": null}),
        json!({"MinEpochID": null}),
        json!({"MinEpochID": null, "ExpectedMinEpochID": 0}),
        json!({"MinEpochID": null, "ExpectedMinEpochID": 10, "Data": null}),
    ] {
        assert_eq!(in_words(&listed(&changes)), "List", "{changes}");
    }
}

#[test]
fn keys_that_are_not_the_signed_ones_are_refused_before_anything_else() {
    let other = Signed { agrees: false, ..listed(&json!({"Revision": 0})) };
    assert_eq!(in_words(&other), "Keys");
    assert_eq!(in_words(&Signed::default()), "Keys");
}

/// A proof of nothing: it is read, and its place is that of no name.
fn no_proof() -> Proof {
    Proof { neighbors: vec![None; 256], verifier: "00".repeat(80) }
}

#[test]
fn nothing_is_proven_without_a_proof() {
    let signed = listed(&json!({}));
    for needed in [needed(&signed).unwrap(), Needed::Nothing] {
        assert_eq!(needed.prove(&root(), "alice@example.org", &no_proof(), Some(&no_proof())), Err(Fault::Place));
    }
    let later = Needed::Later(Verdict::Recent);
    assert_eq!(later.prove(&root(), "alice@example.org", &no_proof(), None), Ok(Verdict::Recent));
}

/// A tree that holds nothing but these lists of the draft's example name, and its proof for the list `of`. Two lists
/// whose numbers differ in the last bit alone lie side by side.
fn tree_of(lists: &[(u32, &str, u32)], of: u32) -> (Root, Proof) {
    let leaf = |revision: u32| {
        let (_, list, since) = lists.iter().find(|(number, ..)| *number == revision)?;
        Some(sha256(&[&sha256(&[list.as_bytes()]), &since.to_be_bytes()]))
    };
    let mut neighbors = vec![None; 256];
    neighbors[255] = leaf(of ^ 1).map(|hash| crate::hex(&hash));
    let pair = [leaf(of & !1).unwrap_or_default(), leaf(of | 1).unwrap_or_default()];
    let place = from_hex::<64>(EXAMPLES[1][2]).unwrap();
    let way = [&place[..28], &of.to_be_bytes()].concat();
    let hash = (0..255).rev().fold(sha256(&[&pair[0], &pair[1]]), |hash, step: usize| {
        let right = (way[step / 8] >> (7 - step % 8)) & 1 == 1;
        if right { sha256(&[&[0; 32], &hash]) } else { sha256(&[&hash, &[0; 32]]) }
    });
    (Root { hash, issued: THEN }, Proof { neighbors, verifier: EXAMPLES[1][3].into() })
}

/// What is said of the list 2, known since epoch 5, when the tree holds `lists`.
fn proven(lists: &[(u32, &str, u32)], after: bool) -> Result<Verdict, Fault> {
    let signed = listed(&json!({"Revision": 2}));
    let (root, proof) = tree_of(lists, 2);
    let (same, next) = tree_of(lists, 3);
    assert_eq!(root.hash, same.hash);
    let key = from_hex(EXAMPLES[1][0]).unwrap();
    needed(&signed).unwrap().prove_by(&key, &root, EXAMPLES[1][1], &proof, after.then_some(&next))
}

#[test]
fn a_list_is_proven_only_as_the_newest() {
    let listed = (2, "the list", 5);
    assert_eq!(proven(&[listed], true), Ok(Verdict::Proven));
    assert_eq!(proven(&[listed], false), Err(Fault::Unreadable), "nothing says that it is the newest");
    assert_eq!(proven(&[listed, (3, "a newer one", 6)], true), Err(Fault::Root), "a newer one hides behind it");
    assert_eq!(proven(&[(2, "another", 5)], true), Err(Fault::Root));
    assert_eq!(proven(&[], true), Err(Fault::Root));
}

/// The draft's example is made with a key of its own, and not with Proton's.
#[test]
fn only_protons_own_key_counts() {
    let (root, proof) = tree_of(&[(2, "the list", 5)], 2);
    let (_, next) = tree_of(&[(2, "the list", 5)], 3);
    let signed = listed(&json!({"Revision": 2}));
    for needed in [needed(&signed).unwrap(), Needed::Nothing] {
        assert_eq!(needed.prove(&root, EXAMPLES[1][1], &proof, Some(&next)), Err(Fault::Place));
    }
}
