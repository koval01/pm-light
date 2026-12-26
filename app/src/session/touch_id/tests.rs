use super::*;

/// A context the system may ask nothing for, so that no test waits for a finger.
fn silent() -> Retained<LAContext> {
    // Safety: a fresh context, used on this thread alone.
    unsafe {
        let context = LAContext::new();
        context.setInteractionNotAllowed(true);
        context
    }
}

#[test]
fn what_no_chip_wrote_opens_nothing_for_good() {
    let strange = serde_json::to_string(&Kept { chip: vec![7; 324], sealed: vec![7; 113] }).unwrap();
    for kept in ["", "{}", "\u{0}", &strange] {
        assert_eq!(open_with(kept, &silent()), Err(Refusal::ForGood), "{kept:?}");
    }
}

/// On a Mac with Touch ID, by hand: GitHub's have no fingers to know.
#[test]
#[ignore = "needs a Mac with a finger known to Touch ID"]
fn the_chip_opens_nothing_without_the_finger() {
    let key: VaultKey = Zeroizing::new([42; KEY_BYTES]);
    let kept = seal(&key).expect("a key of the chip");
    let parts: Kept = serde_json::from_str(&kept).expect("what is kept");
    for part in [&parts.chip, &parts.sealed] {
        assert!(!part.windows(8).any(|window| window == [42; 8]), "the key lies open in what is kept");
    }
    assert_eq!(open_with(&kept, &silent()), Err(Refusal::NotNow));
    // What another key of the chip sealed is not opened by this one, and that is not a question to the person.
    let other: Kept = serde_json::from_str(&seal(&key).expect("another key")).expect("what is kept");
    assert_ne!(other.chip, parts.chip);
}
