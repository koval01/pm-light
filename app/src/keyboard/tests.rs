use super::*;
use crate::{AccountCard, Auth, Covering};
use slint::{
    PhysicalSize, PlatformError, SharedString,
    platform::{
        Key, Platform, WindowAdapter, WindowEvent,
        software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
    },
};
use std::rc::Rc;

struct Headless(Rc<MinimalSoftwareWindow>);

impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        Ok(self.0.clone())
    }
}

/// Lets the window make what it is to show, and do what follows from a change.
fn settle(window: &MinimalSoftwareWindow) {
    for _ in 0..3 {
        slint::platform::update_timers_and_animations();
        window.request_redraw();
        window.draw_if_needed(|renderer| {
            let mut pixels = vec![slint::Rgb8Pixel::default(); 900 * 580];
            renderer.render(&mut pixels, 900);
        });
    }
}

/// The account panel and the settings took the keyboard and went with it: Escape left the letter open, and the arrows
/// did nothing, until a letter was clicked in the list.
#[test]
fn whatever_lay_over_the_mail_gives_the_keys_back() {
    type Cover = (&'static str, fn(&App, bool));
    let covers: [Cover; 6] = [
        ("the account panel", |app, on| {
            app.set_account_card(AccountCard::default());
            app.set_account_open(on);
        }),
        ("the settings", |app, on| app.global::<Settings>().set_open(on)),
        ("the sign-in", |app, on| app.global::<Auth>().set_step(i32::from(on))),
        ("the tour", |app, on| app.set_tour_step(i32::from(on))),
        ("the question about pages", |app, on| app.set_asking_list_style(on)),
        ("the question about addresses", |app, on| app.global::<Covering>().set_asking(on)),
    ];
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Headless(window.clone()))).expect("one platform for this test");
    let app = App::new().expect("the window");
    app.global::<Auth>().set_step(0);
    app.show().expect("shown");
    window.set_size(PhysicalSize::new(900, 580));
    window.dispatch_event(WindowEvent::WindowActiveChanged(true));
    let heard = Rc::new(RefCell::new(Vec::new()));
    let keys = heard.clone();
    app.on_shortcut(move |key| {
        keys.borrow_mut().push(key.to_string());
        true
    });
    let escape = || {
        window.dispatch_event(WindowEvent::KeyPressed { text: SharedString::from(Key::Escape) });
        window.dispatch_event(WindowEvent::KeyReleased { text: SharedString::from(Key::Escape) });
        std::mem::take(&mut *heard.borrow_mut())
    };
    settle(&window);
    assert_eq!(escape(), ["Escape"], "with nothing over the mail");
    let mut deaf = Vec::new();
    for (name, cover) in covers {
        app.invoke_keys_to_mail();
        cover(&app, true);
        settle(&window);
        assert!(escape().is_empty(), "{name} has the keys while it is there");
        cover(&app, false);
        settle(&window);
        if escape() != ["Escape"] {
            deaf.push(name);
        }
    }
    assert!(deaf.is_empty(), "the mail hears no keys after {deaf:?}");
}

/// As in Proton's own client, where the account's switch leaves Escape alone.
#[test]
fn escape_closes_the_mail_with_the_shortcuts_off_too() {
    assert!(heeds("Escape", true) && heeds("r", true));
    assert!(heeds("Escape", false));
    assert!(!heeds("r", false) && !heeds("ArrowDown", false));
}
