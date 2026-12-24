use super::*;

fn covered_kinds(preferences: &Preferences) -> Vec<Private> {
    Private::ALL.into_iter().filter(|kind| covers(preferences, *kind)).collect()
}

fn first_start() -> Preferences {
    Preferences { shown_private: Some(shown_at_first()), ..Preferences::default() }
}

#[test]
fn a_first_start_shows_addresses_and_asks() {
    assert_eq!(covered_kinds(&first_start()), [Private::Recovery, Private::Payment]);
    assert!(waits(&first_start()));
}

/// An update opens nothing by itself: what was covered stays so until the person answers.
#[test]
fn after_an_update_everything_stays_covered_until_the_answer() {
    let updated = Preferences::default();
    assert_eq!(covered_kinds(&updated), Private::ALL);
    assert!(waits(&updated));
}

#[test]
fn who_turned_the_covering_off_before_is_not_asked() {
    let open = Preferences { hide_private: false, ..Preferences::default() };
    assert_eq!(covered_kinds(&open), []);
    assert!(!waits(&open));
}

#[test]
fn the_answer_is_kept_and_not_asked_for_again() {
    for before in [first_start(), Preferences::default()] {
        let mut chosen = before;
        answer(&mut chosen, true);
        assert_eq!(covered_kinds(&chosen), Private::ALL);
        assert!(!waits(&chosen));
        answer(&mut chosen, false);
        assert_eq!(covered_kinds(&chosen), [Private::Recovery, Private::Payment]);
        assert!(!waits(&chosen));
    }
}

#[test]
fn each_switch_changes_its_own_kind_alone() {
    for kind in Private::ALL {
        let id = format!("{SWITCH}{}", kind.id());
        let mut chosen = Preferences::default();
        assert!(set(&mut chosen, &id, false));
        let others: Vec<Private> = Private::ALL.into_iter().filter(|other| *other != kind).collect();
        assert_eq!(covered_kinds(&chosen), others);
        assert!(!waits(&chosen));
        assert!(set(&mut chosen, &id, true));
        assert_eq!(covered_kinds(&chosen), Private::ALL);
    }
}

/// The one switch of older versions was off: turning one kind on covers that one and opens no question.
#[test]
fn a_switch_starts_from_what_the_old_one_said() {
    let mut open = Preferences { hide_private: false, ..Preferences::default() };
    assert!(set(&mut open, "cover:payment", true));
    assert_eq!(covered_kinds(&open), [Private::Payment]);
}

#[test]
fn an_unknown_switch_changes_nothing() {
    for id in ["cover:", "cover:mail", "accounts", "gravatar", ""] {
        let mut chosen = Preferences::default();
        assert!(!set(&mut chosen, id, false), "{id}");
        assert_eq!(chosen, Preferences::default());
    }
}

/// Only a name this version knows shows anything: a damaged or a newer one leaves its kind covered.
#[test]
fn an_unknown_name_in_the_file_shows_nothing() {
    let odd = Preferences { shown_private: Some(vec!["Accounts".into(), "mail".into()]), ..Preferences::default() };
    assert_eq!(covered_kinds(&odd), Private::ALL);
}

#[test]
fn every_kind_has_its_switch_in_the_settings() {
    let rows = switches(str::to_string);
    let ids: Vec<&str> = rows.iter().map(|row| row.id.as_str()).filter(|id| !id.is_empty()).collect();
    assert_eq!(ids, ["cover:accounts", "cover:signIns", "cover:recovery", "cover:payment"]);
}
