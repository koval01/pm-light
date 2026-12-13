use super::*;

#[test]
fn a_worker_gives_back_at_its_first_rest_and_then_not_at_every_one() {
    let now = Instant::now();
    assert!(is_due(None, now));
    assert!(!is_due(Some(now), now + WORKER_KEEPS / 2), "every short rest would cost a tidying");
    assert!(is_due(Some(now), now + WORKER_KEEPS));
}
