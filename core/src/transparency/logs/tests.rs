use super::*;

/// The same logs, listed at another time.
pub fn logs_of(published: u64) -> Logs {
    Logs { published, ..logs() }
}

/// The logs that signed the samples, two of them long closed.
pub fn logs() -> Logs {
    Logs::read(include_str!("../samples/logs.json")).unwrap()
}

#[test]
fn the_list_built_in_can_be_read() {
    let built_in = Logs::built_in();
    assert!(built_in.keys.len() > 20);
    assert!(built_in.published > 1_798_000_000);
    // A point on P-256, not compressed.
    assert!(built_in.keys.values().all(|key| key.len() == 65 && key.first() == Some(&4)));
}

#[test]
fn a_list_is_trusted_for_seventy_days() {
    let list = logs();
    assert_eq!(list.published, 1_798_465_289);
    assert!(list.is_fresh(list.published + 70 * 86_400));
    assert!(!list.is_fresh(list.published + 70 * 86_400 + 1));
    assert!(!Logs::default().is_fresh(list.published));
}

#[test]
fn a_broken_list_is_refused_whole() {
    let list = |time: &str, id: &str, point: &str| {
        Logs::read(&format!(r#"{{"published":"{time}","logs":[{{"id":"{id}","point":"{point}"}}]}}"#))
    };
    let id = STANDARD.encode([1; 32]);
    assert!(list("2026-12-28T13:41:29Z", &id, "BAAA").is_some_and(|logs| logs.key(&[1; 32]).is_some()));
    assert!(list("1969-12-28T13:41:29Z", &id, "BAAA").is_none());
    assert!(list("yesterday", &id, "BAAA").is_none());
    assert!(list("2026-12-28T13:41:29Z", "AQEB", "BAAA").is_none());
    assert!(list("2026-12-28T13:41:29Z", &id, "?").is_none());
    assert!(Logs::read("").is_none());
}
