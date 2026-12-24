use super::{SHOWN, initials, list, others as others_of, split, unread_text};
use crate::{AccountCard, App, Theme};
use pm_light_core::{
    PROTON_API, Service, SessionStore,
    accounts::{Accounts, Keeper, Known, Listed, MOST},
};
use slint::{
    ComponentHandle, Model, PhysicalSize, PlatformError,
    platform::{
        Platform, WindowAdapter,
        software_renderer::{MinimalSoftwareWindow, PremultipliedRgbaColor, RepaintBufferType},
    },
};
use std::{rc::Rc, sync::Arc};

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
fn the_panel_shows_five_accounts_the_pinned_first() {
    for (pinned, others, shown) in [(0, 3, 3), (0, 5, 5), (0, 6, 5), (2, 9, 5), (5, 4, 5), (8, 3, 5), (8, 0, 5)] {
        let (near, rest) = split(listed(pinned, others));
        assert_eq!((near.len(), rest.len()), (shown, pinned + others - shown), "{pinned} pinned, {others} others");
        assert!(near.iter().chain(&rest).all(|one| !one.open));
        assert_eq!(near.iter().filter(|one| one.pinned).count(), pinned.min(SHOWN));
        let marked = others_of(near).iter().filter(|one| one.pinned).count();
        assert_eq!(marked, pinned.min(SHOWN), "the panel marks those that are pinned");
    }
    assert_eq!(SHOWN, 5);
}

/// The words that turn one more account away name the number the core holds to.
#[test]
fn the_words_name_as_many_accounts_as_there_may_be() {
    let words = include_str!("../../ui/account_words.slint");
    assert!(words.contains(&format!("Up to {MOST} accounts can be signed in at once.")));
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

struct Headless(Rc<MinimalSoftwareWindow>);

impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        Ok(self.0.clone())
    }
}

/// The plan came a moment after the panel, and moved every row under it down: a press meant for an account landed
/// above it.
#[test]
fn the_rows_stand_still_when_the_plan_comes() {
    const WIDTH: usize = 900;
    const HEIGHT: usize = 580;
    /// The panel stands to the right of this. What moves left of it is the picture of an empty list.
    const BESIDE: usize = 600;
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Headless(window.clone()))).expect("one platform for this test");
    let app = App::new().expect("the window");
    app.show().expect("shown");
    window.set_size(PhysicalSize::new(900, 580));
    app.set_ready(true);
    app.set_loading(false);
    // The specks over a covered address move with time.
    app.global::<Theme>().set_cover_accounts(false);
    app.set_account_open(true);
    let drawn = |loaded: bool| {
        app.set_account_card(AccountCard {
            name: "Ann Example".into(),
            plan: if loaded { "Mail Plus".into() } else { "".into() },
            storage: if loaded { "2.5 GB of 15 GB".into() } else { "".into() },
            loaded,
            ..AccountCard::default()
        });
        let mut pixels = vec![PremultipliedRgbaColor::default(); WIDTH * HEIGHT];
        slint::platform::update_timers_and_animations();
        window.request_redraw();
        window.draw_if_needed(|renderer| {
            renderer.render(&mut pixels, WIDTH);
        });
        pixels
    };
    let (before, after) = (drawn(false), drawn(true));
    let same = |(before, after): (&[PremultipliedRgbaColor], &[PremultipliedRgbaColor])| {
        before.iter().zip(after).skip(BESIDE).all(|(a, b)| (a.red, a.green, a.blue) == (b.red, b.green, b.blue))
    };
    let changed: Vec<usize> = before
        .chunks(WIDTH)
        .zip(after.chunks(WIDTH))
        .enumerate()
        .filter_map(|(line, pair)| (!same(pair)).then_some(line))
        .collect();
    let (Some(first), Some(last)) = (changed.first(), changed.last()) else { panic!("the plan was not drawn") };
    assert!(last - first < 60, "more than the plan and the space moved: lines {first} to {last}");
}
