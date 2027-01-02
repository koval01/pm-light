use super::*;
use crate::crypto::vrf::tests::EXAMPLES;
use sha2::{Digest, Sha256};

const LIST: &str = r#"[{"Primary":1}]"#;
/// Every byte of it differs, so that none can be read in place of another.
const REVISION: u32 = 0x0001_0203;
const SINCE: u32 = 1509;

// The roots below were worked out apart from this code, with Python's hashlib.
const LISTED: &str = "88c7da85051a8547039871a42fdd90e6532cef001d6165fc1f285b40cccb67aa";
const GIVEN_UP: &str = "da328f9dda8eb0889abfa31442a46717c674a5a19bfbac8426d01c254ff778ec";
const ABSENT: &str = "c0ddb8239f00e8ae2fec05a3d1a6c29868cc68c1e0d38883a5ab9eb0e4bdda9e";
const NEVER: &str = "446e5a9ef7e60b2af43ca27df3250aef653554f97ba2ac6597407e359621cf62";

fn root(hash: &str) -> Root {
    Root { hash: from_hex(hash).unwrap(), issued: 0 }
}

/// A proof with neighbours at these steps, each the hash of its number.
fn proof(steps: &[usize]) -> Proof {
    let neighbors =
        (0..STEPS).map(|step| steps.contains(&step).then(|| crate::hex(&Sha256::digest(step.to_string())))).collect();
    Proof { neighbors, verifier: EXAMPLES[1][3].into() }
}

fn usual() -> Proof {
    proof(&[0, 1, 2, 3, 5, 250])
}

fn check(proof: &Proof, hash: &str, revision: u32, claim: Claim<'_>) -> Result<(), Fault> {
    let [key, name, ..] = EXAMPLES[1];
    proof.check(&from_hex(key).unwrap(), &root(hash), name, revision, claim)
}

#[test]
fn a_list_in_the_tree_is_proven() {
    assert_eq!(check(&usual(), LISTED, REVISION, Claim::Listed { list: LIST, since: SINCE }), Ok(()));
}

#[test]
fn an_address_given_up_is_proven() {
    assert_eq!(check(&usual(), GIVEN_UP, REVISION, Claim::GivenUp { token: "00ff", since: SINCE }), Ok(()));
}

#[test]
fn an_empty_place_is_proven() {
    assert_eq!(check(&usual(), ABSENT, REVISION, Claim::Absent), Ok(()));
    assert_eq!(check(&proof(&[0, 1, 2, 3, 5]), NEVER, 0, Claim::Absent), Ok(()));
}

#[test]
fn another_list_number_or_time_is_refused() {
    for (revision, list, since) in [
        (REVISION, "[]", SINCE),
        (REVISION, LIST, SINCE + 1),
        (REVISION + 1, LIST, SINCE),
        (REVISION - 0x0001_0000, LIST, SINCE),
    ] {
        assert_eq!(check(&usual(), LISTED, revision, Claim::Listed { list, since }), Err(Fault::Root));
    }
}

#[test]
fn one_claim_does_not_pass_for_another() {
    let listed = Claim::Listed { list: LIST, since: SINCE };
    assert_eq!(check(&usual(), ABSENT, REVISION, listed), Err(Fault::Root));
    assert_eq!(check(&usual(), LISTED, REVISION, Claim::Absent), Err(Fault::Root));
}

#[test]
fn a_token_that_could_be_a_list_is_refused() {
    for token in ["", LIST, "00FF", "0g", "00 "] {
        let claim = Claim::GivenUp { token, since: SINCE };
        assert_eq!(check(&usual(), GIVEN_UP, REVISION, claim), Err(Fault::Unreadable));
    }
}

#[test]
fn a_changed_neighbour_is_refused() {
    let claim = Claim::Listed { list: LIST, since: SINCE };
    for step in 0..STEPS {
        let mut changed = usual();
        changed.neighbors[step] = Some("11".repeat(32));
        assert_eq!(check(&changed, LISTED, REVISION, claim), Err(Fault::Root), "step {step}");
    }
}

#[test]
fn a_proof_of_another_shape_is_refused() {
    let claim = Claim::Listed { list: LIST, since: SINCE };
    let mut short = usual();
    short.neighbors.pop();
    let mut long = usual();
    long.neighbors.push(None);
    let mut unreadable = usual();
    unreadable.neighbors[7] = Some("no hash".into());
    let cut = Proof { verifier: "00".repeat(79), ..usual() };
    for bad in [short, long, unreadable, cut] {
        assert_eq!(check(&bad, LISTED, REVISION, claim), Err(Fault::Unreadable));
    }
}

#[test]
fn the_place_of_another_name_is_refused() {
    let key = from_hex(EXAMPLES[1][0]).unwrap();
    let claim = Claim::Listed { list: LIST, since: SINCE };
    assert_eq!(usual().check(&key, &root(LISTED), "s", REVISION, claim), Err(Fault::Place));
}

#[test]
fn a_name_never_listed_is_proven_so() {
    let [key, name, ..] = EXAMPLES[1];
    let never = |steps: &[usize]| proof(steps).check_never_listed(&from_hex(key).unwrap(), &root(NEVER), name);
    assert_eq!(never(&[0, 1, 2, 3, 5]), Ok(()));
    assert_eq!(never(&[0, 1, 2, 3]), Err(Fault::Root));
}

#[test]
fn a_claim_knows_its_first_epoch() {
    assert_eq!(Claim::Listed { list: LIST, since: SINCE }.since(), SINCE);
    assert_eq!(Claim::GivenUp { token: "00ff", since: SINCE }.since(), SINCE);
    assert_eq!(Claim::Absent.since(), 0);
}

#[test]
fn a_list_beside_the_place_means_the_name_was_listed() {
    assert_eq!(proof(&[0, 1, 223]).no_list_beside(), Ok(()));
    assert_eq!(proof(&[0, 1, 224]).no_list_beside(), Err(Fault::Root));
    assert_eq!(proof(&[0, 1, 255]).no_list_beside(), Err(Fault::Root));
}
