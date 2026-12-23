use super::{initials, others};
use proton_core::{
    PROTON_API, Service, SessionStore,
    accounts::{Accounts, Keeper, Known},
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
    fn load(&self) -> proton_core::Result<Option<Known>> {
        Ok(Some(Known { open: "0123456789abcdef".into(), beside: vec!["first".into()] }))
    }
    fn save(&self, _: &Known) {}
}

#[test]
fn the_panel_lists_the_others_and_what_choosing_one_says() {
    let make = |_: &str| Service::undecided(PROTON_API, Arc::new(Nothing), Box::new(|_| {}));
    let accounts = Accounts::new(Arc::new(Two), Box::new(make));
    let listed = others(&accounts);
    let choices: Vec<_> = listed.iter().map(|one| one.choice.to_string()).collect();
    assert_eq!(choices, ["switch:first"], "the one on screen is not among them");
    let slot = choices[0].strip_prefix(super::SWITCH).unwrap();
    assert!(accounts.switch_to(slot).is_some());
    assert_eq!(others(&accounts).iter().next().unwrap().choice, "switch:0123456789abcdef");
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
