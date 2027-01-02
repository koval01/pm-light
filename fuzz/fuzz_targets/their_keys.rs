//! Proton's answer about somebody's keys, read from nothing, and as a true answer with a piece of it written over.
//! While it says that the person is at Proton, they are never taken for someone elsewhere, to whom letters go in the
//! clear.
#![no_main]

use libfuzzer_sys::fuzz_target;
use pm_light_core::crypto::theirs::{AllKeys, Purpose, Theirs, signed_lists, their_keys};
use serde_json::json;
use std::sync::LazyLock;

static ANSWER: LazyLock<Vec<u8>> = LazyLock::new(|| {
    let key = include_str!("../../core/src/crypto/pgp_letters/sender-ecc.pub.asc");
    let row = |source: u8| json!({ "Source": source, "Flags": 3, "PublicKey": key, "Primary": 1 });
    let listed = json!([{ "Primary": 1, "Flags": 3, "Fingerprint": "00", "SHA256Fingerprints": ["00", "00"] }]);
    let list = json!({ "MinEpochID": 1, "MaxEpochID": 2, "Data": listed.to_string(), "Signature": "", "Revision": 1 });
    let answer = json!({
        "Address": { "Keys": [row(0)], "SignedKeyList": list }, "CatchAll": { "Keys": [row(0)], "SignedKeyList": list },
        "Unverified": { "Keys": [row(0), row(1)] }, "Warnings": [], "ProtonMX": true, "IsProton": 0,
    });
    assert!(serde_json::from_value::<AllKeys>(answer.clone()).is_ok(), "the sample is read whole");
    answer.to_string().into_bytes()
});

fuzz_target!(|input: (bool, bool, u16, &[u8])| {
    let (whole, sending, at, piece) = input;
    let answer = if whole {
        piece.to_vec()
    } else {
        let start = usize::from(at) % ANSWER.len();
        let end = ANSWER.len().min(start + piece.len());
        [&ANSWER[..start], piece, &ANSWER[end..]].concat()
    };
    let Ok(keys) = serde_json::from_slice::<AllKeys>(&answer) else { return };
    let at_proton = keys.proton_mx;
    let purpose = if sending { Purpose::Encrypting } else { Purpose::Verifying };
    if let Ok(again) = serde_json::from_slice::<AllKeys>(&answer)
        && let Ok(lists) = signed_lists(again, purpose)
    {
        assert!(matches!(lists.len(), 1 | 2), "the address, and its domain at most");
        assert!(lists.iter().filter(|signed| signed.counts).count() <= 1, "one list stands behind the keys used");
    }
    if let Ok(theirs) = their_keys(keys, purpose) {
        assert!(!at_proton || !matches!(theirs, Theirs::Outside), "someone at Proton taken for someone elsewhere");
    }
});
