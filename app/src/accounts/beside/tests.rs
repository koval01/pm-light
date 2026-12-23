use super::Turn;

#[test]
fn a_check_waits_for_the_one_before_it() {
    let first = Turn::take();
    assert!(first.is_some());
    assert!(Turn::take().is_none());
    drop(first);
    assert!(Turn::take().is_some());
}
