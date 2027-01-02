use super::*;
use proton_crypto_account::proton_crypto::crypto::AccessKeyInfo;
use serde_json::{Value, json};

const ALICE: &str = include_str!("../pgp_letters/sender-ecc.pub.asc");
const OTHER: &str = include_str!("../pgp_letters/stranger.pub.asc");
const RSA: &str = include_str!("../pgp_letters/sender-rsa2048.pub.asc");
/// Not compromised and not obsolete, and the same with encryption turned off.
const GOOD: u32 = 3;
const BARRED: u32 = 7;

/// These keys with the list their owner signed for them, the first being the primary one.
fn group(keys: &[(u32, &str)]) -> Value {
    let pgp = new_pgp_provider();
    let listed: Vec<Value> = keys
        .iter()
        .enumerate()
        .filter_map(|(index, (flags, armored))| {
            let key = pgp.public_key_import(armored, DataEncoding::Armor).ok()?;
            let prints: Vec<_> = key.sha256_key_fingerprints().iter().map(ToString::to_string).collect();
            let print = key.key_fingerprint().to_string();
            Some(json!({
                "Primary": u8::from(index == 0), "Flags": flags, "Fingerprint": print, "SHA256Fingerprints": prints,
            }))
        })
        .collect();
    let list = json!({
        "MinEpochID": 1, "MaxEpochID": 2, "ExpectedMinEpochID": null, "Data": json!(listed).to_string(),
        "ObsolescenceToken": null, "Signature": "a signature", "Revision": 1,
    });
    json!({ "Keys": rows(keys, 0), "SignedKeyList": if keys.is_empty() { Value::Null } else { list } })
}

fn rows(keys: &[(u32, &str)], source: u8) -> Vec<Value> {
    let row = |(index, (flags, key))| json!({ "Source": source, "Flags": flags, "PublicKey": key, "Primary": u8::from(index == 0) });
    keys.iter().copied().enumerate().map(row).collect()
}

/// What Proton answers about someone with these keys, whose domain is or is not kept at Proton.
pub fn answer(keys: &[(u32, &str)], at_proton: bool) -> Value {
    json!({ "Code": 1000, "Address": group(keys), "ProtonMX": at_proton, "Warnings": [], "IsProton": 0 })
}

fn with(mut answer: Value, name: &str, value: Value) -> Value {
    answer[name] = value;
    answer
}

fn read(answer: &Value, purpose: Purpose) -> Result<Theirs> {
    their_keys(serde_json::from_value(answer.clone()).unwrap(), purpose)
}

/// The prints and flags of the keys, or the word for having none to look at.
fn seen(answer: &Value, purpose: Purpose) -> std::result::Result<Vec<(u32, String)>, &'static str> {
    match read(answer, purpose).unwrap() {
        Theirs::Inside(keys) => Ok(keys.iter().map(|key| (key.flags, print(&key.public_key))).collect()),
        Theirs::EncryptionOff => Err("off"),
        Theirs::Outside => Err("outside"),
    }
}

fn print(armored: &str) -> String {
    new_pgp_provider().public_key_import(armored, DataEncoding::Armor).unwrap().key_fingerprint().to_string()
}

fn keys(keys: &[(u32, &str)]) -> Vec<(u32, String)> {
    keys.iter().map(|(flags, key)| (*flags, print(key))).collect()
}

const BOTH: [Purpose; 2] = [Purpose::Encrypting, Purpose::Verifying];

#[test]
fn someone_at_proton_has_the_keys_of_their_address() {
    for purpose in BOTH {
        assert_eq!(seen(&answer(&[(GOOD, ALICE), (1, RSA)], true), purpose), Ok(keys(&[(GOOD, ALICE), (1, RSA)])));
        assert_eq!(
            seen(&answer(&[(GOOD, ALICE)], false), purpose),
            Ok(keys(&[(GOOD, ALICE)])),
            "whoever takes the mail"
        );
    }
}

#[test]
fn someone_elsewhere_has_none() {
    let wkd = with(answer(&[], false), "Unverified", json!({ "Keys": rows(&[(GOOD, OTHER)], 1) }));
    for purpose in BOTH {
        assert_eq!(seen(&answer(&[], false), purpose), Err("outside"));
        assert_eq!(seen(&wkd, purpose), Err("outside"), "a key their own server gave");
        // A Proton account under an address elsewhere: its keys are not for mail.
        assert_eq!(seen(&answer(&[(BARRED, ALICE)], false), purpose), Err("outside"));
    }
}

#[test]
fn encryption_turned_off_is_for_letters_to_them_and_not_for_their_signature() {
    let off = answer(&[(BARRED, ALICE)], true);
    assert_eq!(seen(&off, Purpose::Encrypting), Err("off"));
    assert_eq!(seen(&off, Purpose::Verifying), Ok(keys(&[(BARRED, ALICE)])));
    let half = answer(&[(BARRED, ALICE), (GOOD, RSA)], true);
    assert_eq!(seen(&half, Purpose::Encrypting), Ok(keys(&[(GOOD, RSA)])));
}

#[test]
fn the_keys_of_a_whole_domain_and_old_unverified_ones_count_only_without_the_addresses_own() {
    let catch_all = |mine: &[(u32, &str)]| with(answer(mine, true), "CatchAll", group(&[(GOOD, OTHER)]));
    let old =
        |mine: &[(u32, &str)]| with(answer(mine, true), "Unverified", json!({ "Keys": rows(&[(GOOD, OTHER)], 0) }));
    for purpose in BOTH {
        for given in [catch_all(&[]), old(&[])] {
            assert_eq!(seen(&given, purpose), Ok(keys(&[(GOOD, OTHER)])));
        }
        for given in [catch_all(&[(GOOD, ALICE)]), old(&[(GOOD, ALICE)])] {
            assert_eq!(seen(&given, purpose), Ok(keys(&[(GOOD, ALICE)])));
        }
    }
}

/// Each of these would go out in the clear if it were taken for someone elsewhere, or for encryption turned off.
#[test]
fn someone_at_proton_without_a_usable_key_is_not_taken_for_someone_elsewhere() {
    let cases = [
        ("no key at all", answer(&[], true)),
        ("a key that cannot be read", answer(&[(GOOD, "not a key")], true)),
        ("the same, the domain said to be elsewhere", answer(&[(GOOD, "not a key")], false)),
        ("encryption off, beside a key that cannot be read", answer(&[(BARRED, ALICE), (GOOD, "not a key")], true)),
        ("encryption off by an obsolete key", answer(&[(5, ALICE)], true)),
        ("a domain's key that cannot be read", with(answer(&[], false), "CatchAll", group(&[(GOOD, "not a key")]))),
        (
            "an unverified one that cannot be read",
            with(answer(&[], false), "Unverified", json!({ "Keys": rows(&[(GOOD, "not a key")], 0) })),
        ),
    ];
    for (what, given) in cases {
        assert_eq!(seen(&given, Purpose::Encrypting), Ok(vec![]), "{what}");
    }
}

#[test]
fn a_key_that_cannot_be_read_does_not_take_the_others_along() {
    let given = answer(&[(GOOD, "not a key"), (GOOD, ALICE)], true);
    for purpose in BOTH {
        assert_eq!(seen(&given, purpose), Ok(keys(&[(GOOD, ALICE)])));
    }
}

#[test]
fn a_flood_of_keys_is_refused_wherever_it_comes() {
    let many = |count: usize| rows(&vec![(GOOD, "x"); count], 0);
    let split = |own: usize, all: usize, old: usize| {
        let given = with(answer(&[], true), "Address", json!({ "Keys": many(own), "SignedKeyList": null }));
        let given = with(given, "CatchAll", json!({ "Keys": many(all), "SignedKeyList": null }));
        with(given, "Unverified", json!({ "Keys": many(old) }))
    };
    for (own, all, old) in [(101, 0, 0), (0, 101, 0), (0, 0, 101), (40, 40, 21)] {
        assert!(read(&split(own, all, old), Purpose::Encrypting).is_err(), "{own}, {all}, {old}");
    }
    assert!(read(&split(40, 40, 20), Purpose::Encrypting).is_ok());
}

fn agreeing(group: &Value) -> bool {
    let group: APIPublicAddressKeyGroup = serde_json::from_value(group.clone()).unwrap();
    agrees(&group.import(&new_pgp_provider()).unwrap())
}

#[test]
fn keys_are_those_of_the_signed_list_in_any_order() {
    assert!(agreeing(&group(&[(GOOD, ALICE), (1, RSA)])));
    let mut turned = group(&[(GOOD, ALICE), (1, RSA)]);
    turned["Keys"].as_array_mut().unwrap().reverse();
    assert!(agreeing(&turned));
    // Some old accounts have a key twice.
    assert!(agreeing(&group(&[(GOOD, ALICE), (GOOD, ALICE)])));
    assert!(agreeing(&group(&[])), "nobody, and no list");
}

#[test]
fn a_key_the_signed_list_does_not_have_so_is_noticed() {
    let honest = group(&[(GOOD, ALICE), (1, RSA)]);
    let with_keys = |keys: &[(u32, &str)]| with(honest.clone(), "Keys", json!(rows(keys, 0)));
    let with_list = |change: &dyn Fn(&mut Value)| {
        let mut group = honest.clone();
        let mut listed: Value = serde_json::from_str(group["SignedKeyList"]["Data"].as_str().unwrap()).unwrap();
        change(&mut listed);
        group["SignedKeyList"]["Data"] = json!(listed.to_string());
        group
    };
    let cases = [
        ("another key", with_keys(&[(GOOD, OTHER), (1, RSA)])),
        ("one more", with_keys(&[(GOOD, ALICE), (1, RSA), (GOOD, OTHER)])),
        ("one less", with_keys(&[(GOOD, ALICE)])),
        ("none", with_keys(&[])),
        ("other flags", with_keys(&[(GOOD, ALICE), (GOOD, RSA)])),
        ("another primary", with_keys(&[(1, RSA), (GOOD, ALICE)])),
        ("another subkey", with_list(&|listed| listed[0]["SHA256Fingerprints"][1] = json!("00"))),
        ("another print", with_list(&|listed| listed[0]["Fingerprint"] = json!("00"))),
        ("no list", with(honest.clone(), "SignedKeyList", Value::Null)),
    ];
    for (what, group) in cases {
        assert!(!agreeing(&group), "{what}");
    }
    let mut broken = honest.clone();
    broken["SignedKeyList"]["Data"] = json!("not a list");
    assert!(!agreeing(&broken), "a list that cannot be read");
}

#[test]
fn the_keys_of_the_whole_domain_have_a_list_of_their_own() {
    let signed = |answer: Value| {
        as_signed(&serde_json::from_value::<AllKeys>(answer).unwrap().import(&new_pgp_provider()).unwrap())
    };
    let honest = group(&[(GOOD, OTHER)]);
    let unsigned = with(honest.clone(), "SignedKeyList", Value::Null);
    let alice = answer(&[(GOOD, ALICE)], true);
    assert!(signed(alice.clone()));
    assert!(signed(with(alice.clone(), "CatchAll", honest)));
    assert!(!signed(with(alice.clone(), "CatchAll", unsigned.clone())));
    assert!(!signed(with(alice, "Address", unsigned)));
}

#[test]
fn an_address_given_up_has_a_list_without_keys() {
    let mut given_up = group(&[(GOOD, ALICE)]);
    given_up["SignedKeyList"]["Data"] = Value::Null;
    assert!(!agreeing(&given_up), "it still has a key");
    given_up["Keys"] = json!([]);
    assert!(agreeing(&given_up));
}

/// Of each list behind the keys: whether it is a domain's, whether it counts, and whether the keys are its own.
fn lists(answer: &Value, purpose: Purpose) -> Vec<(bool, bool, bool)> {
    let lists = signed_lists(serde_json::from_value(answer.clone()).unwrap(), purpose).unwrap();
    lists.iter().map(|signed| (signed.of_domain, signed.counts, signed.agrees)).collect()
}

#[test]
fn the_list_beside_the_keys_in_use_is_the_one_that_counts() {
    let domain = group(&[(GOOD, OTHER)]);
    let alice = answer(&[(GOOD, ALICE)], true);
    let nobody = answer(&[], true);
    let old = with(nobody.clone(), "Unverified", json!({ "Keys": rows(&[(GOOD, OTHER)], 0) }));
    let barred = answer(&[(BARRED, ALICE)], false);
    for purpose in BOTH {
        assert_eq!(lists(&alice, purpose), [(false, true, true)]);
        assert_eq!(lists(&with(alice.clone(), "CatchAll", domain.clone()), purpose), [(false, true, true)]);
        let of_domain = with(nobody.clone(), "CatchAll", domain.clone());
        assert_eq!(lists(&of_domain, purpose), [(false, false, true), (true, true, true)]);
        for none_counts in [&nobody, &old] {
            assert_eq!(lists(none_counts, purpose), [(false, false, true), (true, false, true)]);
        }
        assert_eq!(lists(&barred, purpose), [(false, false, true)], "its domain was not said to have none");
        assert_eq!(
            lists(&with(barred.clone(), "CatchAll", domain.clone()), purpose),
            [(false, false, true), (true, true, true)]
        );
    }
    assert_eq!(lists(&answer(&[(BARRED, ALICE)], true), Purpose::Encrypting), [(false, true, true)], "turned off");
}

#[test]
fn keys_beside_a_list_that_does_not_name_them_do_not_agree() {
    let with_data = |keys: &[(u32, &str)], data: Value| {
        let mut alice = answer(&[(GOOD, ALICE)], true);
        alice["Address"]["Keys"] = json!(rows(keys, 0));
        alice["Address"]["SignedKeyList"]["Data"] = data;
        lists(&alice, Purpose::Encrypting)[0].2
    };
    assert!(!with_data(&[(GOOD, OTHER)], answer(&[(GOOD, ALICE)], true)["Address"]["SignedKeyList"]["Data"].clone()));
    assert!(!with_data(&[], json!("[]")), "a list of no one");
    assert!(with_data(&[(GOOD, ALICE)], Value::Null), "the tree is to say what stands there");
}

#[test]
fn a_flood_of_keys_is_refused_before_its_lists_are_read() {
    let flood =
        with(answer(&[], true), "Address", json!({ "Keys": rows(&[(GOOD, "x"); 101], 0), "SignedKeyList": null }));
    assert!(signed_lists(serde_json::from_value(flood).unwrap(), Purpose::Encrypting).is_err());
}

/// An honest account must not be accused over a key that only this app cannot read, nor a false key hide behind one.
#[test]
fn a_key_that_cannot_be_read_leaves_no_verdict_unless_another_is_false() {
    let agree = |keys: &[(u32, &str)], name: &str| {
        let given = with(group(&[(GOOD, ALICE), (1, RSA)]), "Keys", json!(rows(keys, 0)));
        let given = with(answer(&[], true), name, given);
        let lists = signed_lists(serde_json::from_value(given).unwrap(), Purpose::Encrypting).ok()?;
        lists.last().map(|signed| signed.agrees)
    };
    for name in ["Address", "CatchAll"] {
        assert_eq!(agree(&[(GOOD, ALICE), (1, "not a key")], name), None, "{name}");
        assert_eq!(agree(&[(GOOD, "not a key")], name), None, "{name}");
        assert_eq!(agree(&[(GOOD, OTHER), (1, "not a key")], name), Some(false), "{name}: a false key beside it");
        assert_eq!(agree(&[(GOOD, ALICE)], name), Some(false), "{name}: one key is not there at all");
        assert_eq!(agree(&[(GOOD, ALICE), (1, RSA), (1, "x")], name), Some(true), "{name}: one the list may not have");
    }
}
