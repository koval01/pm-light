use super::*;
use slint::{
    LogicalPosition, PhysicalSize, PlatformError,
    platform::{
        Platform, PointerEventButton, WindowAdapter, WindowEvent,
        software_renderer::{MinimalSoftwareWindow, PremultipliedRgbaColor, RepaintBufferType},
    },
};
use std::rc::Rc;

thread_local! {
    static CLOCK: Cell<Duration> = const { Cell::new(Duration::ZERO) };
}

struct Headless(Rc<MinimalSoftwareWindow>);

impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        Ok(self.0.clone())
    }

    fn duration_since_start(&self) -> Duration {
        CLOCK.get()
    }
}

/// Lets a second pass, drawn: until then the envelope of the start lies over the window.
fn settle(window: &MinimalSoftwareWindow, size: PhysicalSize) {
    let count = |length: u32| usize::try_from(length).expect("a length");
    let mut pixels = vec![PremultipliedRgbaColor::default(); count(size.width) * count(size.height)];
    for _ in 0..20 {
        CLOCK.set(CLOCK.get() + Duration::from_millis(50));
        slint::platform::update_timers_and_animations();
        window.request_redraw();
        window.draw_if_needed(|renderer| {
            renderer.render(&mut pixels, count(size.width));
        });
    }
}

fn click(window: &slint::Window, x: f32, y: f32) {
    let position = LogicalPosition::new(x, y);
    let button = PointerEventButton::Left;
    window.dispatch_event(WindowEvent::PointerMoved { position });
    window.dispatch_event(WindowEvent::PointerPressed { position, button });
    window.dispatch_event(WindowEvent::PointerReleased { position, button });
}

#[test]
fn only_its_own_argument_with_a_folder_asks_for_it() {
    let given = |argument: &str| asked_in([argument.to_string()].into_iter());
    assert_eq!(given("--check-systems=there"), Some(PathBuf::from("there")));
    assert_eq!(given("--check-systems="), None);
    assert_eq!(given("--check-system=there"), None);
}

/// The check presses where these say: each must be the button it is named for, in a small window and in a large one.
#[test]
fn every_button_is_where_the_check_presses() {
    let drawn = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Headless(drawn.clone()))).expect("the first platform on this thread");
    let app = App::new().expect("the window");
    app.show().expect("a window to show");
    words::mailbox(&app);
    app.set_has_mail(true);
    app.set_opening(false);
    let heard = Rc::new(RefCell::new(Vec::new()));
    let more = heard.clone();
    app.on_more_requested(move || more.borrow_mut().push("more".to_string()));
    let menus = heard.clone();
    app.on_menu(move |kind| menus.borrow_mut().push(kind.to_string()));
    for size in [SIZE, LogicalSize::new(1280.0, 820.0)] {
        let whole = PhysicalSize::new(crate::numbers::pixels(size.width), crate::numbers::pixels(size.height));
        drawn.set_size(whole);
        settle(&drawn, whole);
        for (name, x, y) in places(size).into_iter().take(BUTTONS.len()) {
            click(app.window(), x, y);
            let pressed = heard.take();
            // Where it is now, for whoever moved it.
            let found: Vec<_> = (0..90_u8)
                .map(|step| f32::from(step) * 4.0)
                .filter(|right| {
                    click(app.window(), size.width - right, y);
                    heard.take() == [name]
                })
                .collect();
            assert_eq!(pressed, [name], "at {size:?}; it is {found:?} from the right");
        }
    }
}

#[test]
fn a_word_is_taken_once_and_answered_whole() {
    let folder = std::env::temp_dir().join(format!("pm-light-system-check-{}", std::process::id()));
    fs::create_dir_all(&folder).expect("a folder");
    fs::write(folder.join("ask"), "7 unread 3\n").expect("a word");
    assert_eq!(taken(&folder), Some(("7".to_string(), "unread 3".to_string())));
    assert_eq!(taken(&folder), None);
    write_whole(&folder, "heard", "7");
    assert_eq!(fs::read_to_string(folder.join("heard")).expect("an answer"), "7");
    assert!(!folder.join("heard.part").exists());
    fs::remove_dir_all(&folder).expect("nothing left");
}
