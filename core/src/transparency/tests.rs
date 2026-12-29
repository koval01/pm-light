use super::*;
use logs::tests::{logs, logs_of};

/// When Proton had the certificate of its epoch 1509, in March 2024.
const THEN: u64 = 1_709_529_634;

fn epoch() -> Epoch {
    let text = serde_json::json!({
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
    });
    serde_json::from_value(text).unwrap()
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
            Epoch { prev_chain_hash: bad.clone(), ..epoch() },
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
