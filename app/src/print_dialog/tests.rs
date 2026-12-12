use super::*;

#[test]
fn the_codes_are_offered_only_in_a_build_that_prints_them() {
    let offered = |key: &str| SWITCHES.iter().any(|(id, _, _)| *id == key);
    for key in ["checkCode", "seal"] {
        assert_eq!(offered(key), cfg!(feature = "proofs"), "{key}");
    }
    assert!(offered("headers") && offered("holeMark"));
}

#[test]
fn every_switch_has_its_place_in_the_options() {
    let mut options = PrintOptions::default();
    for (key, _, _) in SWITCHES {
        assert!(flag(&mut options, key).is_some(), "{key}");
    }
}
