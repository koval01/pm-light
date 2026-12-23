use super::places::Place;

#[test]
fn only_a_few_notifications_are_waited_for_at_once() {
    let mut places: Vec<_> = (0..4).map(|_| Place::take()).collect();
    assert!(places.iter().all(Option::is_some));
    assert!(Place::take().is_none());
    places.pop();
    assert!(Place::take().is_some());
}
