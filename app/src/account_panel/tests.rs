use super::{SHOWN, initials, list, split, unread_text};
use crate::AccountCard;
use pm_light_core::{
    PROTON_API, Service, SessionStore,
    accounts::{Accounts, Keeper, Known, Listed},
};
use slint::Model;
use std::sync::Arc;

struct Nothing;

impl SessionStore for Nothing {
    fn load(&self) -> Option<String> {
        None
    }
    fn save(&self, _: &str) {}
    fn clear(&self) {}
    fn load_attempts(&self) -> Option<String> {
        None
    }
    fn save_attempts(&self, _: &str) {}
    fn clear_attempts(&self) {}
}

struct Two;

impl Keeper for Two {
    fn load(&self) -> pm_light_core::Result<Option<Known>> {
        Ok(Some(Known { open: "0123456789abcdef".into(), beside: vec!["first".into()], pinned: vec![] }))
    }
    fn save(&self, _: &Known) {}
}

#[test]
fn the_panel_lists_the_others_and_what_choosing_one_says() {
    let make = |_: &str| Service::undecided(PROTON_API, Arc::new(Nothing), Box::new(|_| {}));
    let accounts = Accounts::new(Arc::new(Two), Box::new(make));
    let mut card = AccountCard::default();
    list(&accounts, &mut card);
    assert!(!card.more);
    let choices: Vec<_> = card.others.iter().map(|one| one.choice.to_string()).collect();
    assert_eq!(choices, ["switch:first"], "the one on screen is not among them");
    let slot = choices[0].strip_prefix(super::SWITCH).unwrap();
    assert!(accounts.switch_to(slot).is_some());
    list(&accounts, &mut card);
    assert_eq!(card.others.iter().next().unwrap().choice, "switch:0123456789abcdef");
}

/// The one on screen, so many pinned, and so many others, in the order the core lists them.
fn listed(pinned: usize, others: usize) -> Vec<Listed> {
    let one = |slot: usize| Listed { slot: slot.to_string(), pinned: slot < pinned, ..Listed::default() };
    let open = Listed { open: true, ..Listed::default() };
    (0..pinned).map(one).chain([open]).chain((pinned..pinned + others).map(one)).collect()
}

#[test]
fn the_panel_shows_five_accounts_and_every_pinned_one() {
    for (pinned, others, shown) in [(0, 3, 3), (0, 5, 5), (0, 6, 5), (2, 10, 5), (5, 4, 5), (8, 4, 8), (8, 0, 8)] {
        let (near, rest) = split(listed(pinned, others));
        assert_eq!((near.len(), rest.len()), (shown, pinned + others - shown), "{pinned} pinned, {others} others");
        assert!(near.iter().chain(&rest).all(|one| !one.open));
        assert!(rest.iter().all(|one| !one.pinned));
    }
    assert_eq!(SHOWN, 5);
}

#[test]
fn unread_mail_past_a_thousand_is_not_counted_out() {
    let texts = [0, 1, 999, 1000, u64::MAX].map(unread_text);
    assert_eq!(texts, ["", "1", "999", "999+", "999+"]);
}

#[test]
fn the_picture_takes_the_first_letters_of_the_name() {
    assert_eq!(initials("Yaroslav Koval", "y@example.com"), "YK");
    // Letters outside ASCII are made capital too, written as escapes to keep the source in English.
    assert_eq!(initials("\u{e9}lodie \u{142}ukasz", "e@example.com"), "\u{c9}\u{141}");
    assert_eq!(initials("Anna Maria Schmidt", "a@example.com"), "AM");
    assert_eq!(initials("  madonna  ", "m@example.com"), "M");
}

#[test]
fn without_a_name_the_address_gives_the_letter() {
    assert_eq!(initials("", "koval@example.com"), "K");
    assert_eq!(initials("   ", "_x@example.com"), "X");
    assert_eq!(initials("", ""), "");
}

#[test]
fn signs_in_a_name_are_passed_over() {
    assert_eq!(initials("(Work) Koval", ""), "WK");
    assert_eq!(initials("— ·", "q@example.com"), "Q");
}
