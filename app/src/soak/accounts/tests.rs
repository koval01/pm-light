use super::*;

fn watch() -> AccountsWatch {
    let logs = ["first", "other"].map(|slot| (slot.to_string(), Arc::new(RequestLog::new())));
    AccountsWatch::of(logs.into(), "first".to_string())
}

fn ids(names: &[&str]) -> impl Iterator<Item = String> {
    names.iter().map(ToString::to_string).collect::<Vec<_>>().into_iter()
}

fn resting(slot: &str, asked: usize, seconds: u64) -> Vec<Resting> {
    vec![Resting { slot: slot.to_string(), asked, for_long: Duration::from_secs(seconds) }]
}

#[test]
fn mail_of_one_account_listed_in_another_is_counted() {
    let mut watch = watch();
    watch.seen("first".into(), ids(&["a", "b"]));
    watch.seen("first".into(), ids(&["a", "b", "c"]));
    watch.seen("other".into(), ids(&["d"]));
    assert_eq!((watch.switches, watch.strays), (1, 0));
    watch.seen("other".into(), ids(&["d", "b", "c"]));
    assert_eq!(watch.strays, 2);
    watch.seen("first".into(), ids(&["a"]));
    assert_eq!((watch.switches, watch.strays), (2, 2));
}

#[test]
fn an_account_is_counted_only_in_a_minute_it_rested_from_end_to_end() {
    let mut watch = watch();
    let figures = |watch: &AccountsWatch| (watch.minutes, watch.asked, watch.most);
    // It gave the window up half a minute ago, and what it asked for then may still go out.
    watch.compare(resting("other", 40, 30));
    watch.compare(resting("other", 50, 90));
    assert_eq!(figures(&watch), (0, 0, 0));
    watch.compare(resting("other", 52, 150));
    watch.compare(resting("other", 53, 210));
    assert_eq!(figures(&watch), (2, 3, 2));
    // The other one rests now.
    watch.compare(resting("first", 900, 10));
    assert_eq!(figures(&watch), (2, 3, 2));
    // It took the window and gave it up again within the minute.
    watch.compare(resting("other", 60, 100));
    watch.compare(resting("other", 95, 65));
    assert_eq!(figures(&watch), (2, 3, 2));
}

/// Seen on Linux: the other account took the window a second before the minute's turn, and its opening was counted as
/// nine requests of an account at rest.
#[test]
fn an_account_opened_just_before_the_minute_turns_is_not_at_rest() {
    let mut watch = watch();
    watch.before = resting("other", 0, 90);
    watch.since = Instant::now().checked_sub(Duration::from_secs(150)).unwrap();
    watch.minute_with(Some("other".into()));
    assert_eq!((watch.minutes, watch.switches), (0, 1));
    let slots: Vec<&str> = watch.before.iter().map(|one| one.slot.as_str()).collect();
    assert_eq!(slots, ["first"]);
    // Without a change of the window, the minute counts.
    watch.before = resting("first", 0, 90);
    watch.since = Instant::now().checked_sub(Duration::from_secs(150)).unwrap();
    watch.minute_with(Some("other".into()));
    assert_eq!((watch.minutes, watch.switches), (1, 1));
}

#[test]
fn the_account_on_screen_is_not_one_at_rest() {
    let mut watch = watch();
    watch.minute();
    let slots: Vec<&str> = watch.before.iter().map(|one| one.slot.as_str()).collect();
    assert_eq!(slots, ["other"]);
}

#[test]
fn the_report_holds_numbers_alone() {
    let mut watch = watch();
    watch.seen("other".into(), ids(&["d"]));
    let expected = "accounts=2\naccounts at the end=1\naccount switches=1\nmails of another account=0\n\
                    minutes at rest=0\nasked at rest=0\nmost at rest in a minute=0\n";
    assert_eq!(watch.report_with(1), expected);
}
