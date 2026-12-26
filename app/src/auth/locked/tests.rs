use super::*;
use crate::{
    Settings, auth,
    auth::{STEP_NONE, STEP_WAITING},
    keyboard, settings, tray,
};
use pm_light_core::{
    AuthStep, PROTON_API, SessionStore,
    accounts::{Keeper, Known},
};
use slint::{
    PlatformError,
    platform::{
        Platform, WindowAdapter,
        software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
    },
};
use std::{cell::Cell, rc::Rc};

struct Headless(Rc<MinimalSoftwareWindow>);

impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        Ok(self.0.clone())
    }
}

struct Nothing;

impl SessionStore for Nothing {
    fn load(&self) -> Option<String> {
        None
    }
    fn save(&self, _: &str) {}
    fn clear(&self) {}
}

impl Keeper for Nothing {
    fn load(&self) -> pm_light_core::Result<Option<Known>> {
        Ok(None)
    }
    fn save(&self, _: &Known) {}
}

fn window() -> (App, &'static Accounts) {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Headless(window))).expect("one platform for this test");
    let make = |_: &str| Service::undecided(PROTON_API, Arc::new(Nothing), Box::new(|_| {}));
    let accounts = Box::leak(Box::new(Accounts::new(Arc::new(Nothing), Box::new(make))));
    (App::new().expect("the window"), accounts)
}

/// The palette, by its key and from the menu, led to the settings over the lock, and there to the lock's own switch.
#[test]
fn nothing_opens_over_the_lock() {
    let (app, accounts) = window();
    let letters = Rc::new(Cell::new(0));
    let begun = letters.clone();
    app.on_compose(move |_| begun.set(begun.get() + 1));
    keyboard::connect(accounts, &app);
    for (step, opens) in [(STEP_LOCKED, false), (STEP_WAITING, true)] {
        app.global::<Auth>().set_step(step);
        settings::open(&accounts.open(), &app, "about");
        assert_eq!(app.global::<Settings>().get_open(), opens, "the settings at step {step}");
        app.global::<Settings>().set_open(false);
        letters.set(0);
        tray::chosen::handle(&app, crate::menu::COMPOSE);
        assert_eq!(letters.get(), i32::from(opens), "a letter from the menu at step {step}");
        assert_eq!(app.invoke_shortcut("Command+K".into()), opens, "the palette at step {step}");
    }
}

/// With the account panel open, the addresses of every account stayed over the lock, and with them the way to the settings.
#[test]
fn the_account_panel_goes_with_the_mailbox() {
    let (app, _) = window();
    app.set_account_open(true);
    auth::clear_mailbox(&app);
    assert!(!app.get_account_open());
}

/// The answer to an opening may come after the lock, and must not take the lock away.
#[test]
fn an_account_that_opened_too_late_does_not_take_the_lock_away() {
    let (app, accounts) = window();
    app.global::<Auth>().set_step(STEP_LOCKED);
    auth::apply(&accounts.open(), &app, &app.as_weak(), AuthStep::Ready);
    assert_eq!(app.global::<Auth>().get_step(), STEP_LOCKED);
    assert_ne!(STEP_LOCKED, STEP_NONE);
}
