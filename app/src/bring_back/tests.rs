use super::bring_back;
use crate::App;
use slint::{
    ComponentHandle, PlatformError,
    platform::{
        Platform, WindowAdapter,
        software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
    },
};
use std::rc::Rc;

struct Headless;

impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        Ok(MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer))
    }
}

/// On macOS the toolkit went on calling a window minimised that the system had on the screen again.
#[test]
fn a_window_brought_back_is_not_minimised_for_the_toolkit() {
    slint::platform::set_platform(Box::new(Headless)).expect("the first platform on this thread");
    let app = App::new().expect("the window");
    app.window().set_minimized(true);
    assert!(app.window().is_minimized());
    bring_back(&app);
    assert!(!app.window().is_minimized());
}
