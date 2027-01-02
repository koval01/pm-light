use super::*;
use slint::{
    LogicalPosition, PhysicalSize, PlatformError,
    platform::{
        Platform, PointerEventButton, WindowAdapter, WindowEvent,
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
    app.set_ready(true);
    app.set_loading(false);
    app.set_has_mail(true);
    let heard = Rc::new(RefCell::new(Vec::new()));
    let more = heard.clone();
    app.on_more_requested(move || more.borrow_mut().push("more".to_string()));
    let menus = heard.clone();
    app.on_menu(move |kind| menus.borrow_mut().push(kind.to_string()));
    for size in [SIZE, LogicalSize::new(1280.0, 820.0)] {
        drawn.set_size(PhysicalSize::new(crate::numbers::pixels(size.width), crate::numbers::pixels(size.height)));
        for (name, x, y) in places(size).into_iter().take(BUTTONS.len()) {
            let position = LogicalPosition::new(x, y);
            let button = PointerEventButton::Left;
            app.window().dispatch_event(WindowEvent::PointerMoved { position });
            app.window().dispatch_event(WindowEvent::PointerPressed { position, button });
            app.window().dispatch_event(WindowEvent::PointerReleased { position, button });
            assert_eq!(heard.take(), [name], "at {size:?}");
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
