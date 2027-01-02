//! Escape for a question in any language. macOS gives the key to a button called "Cancel" and to no other, and `rfd`,
//! which shows the question, has no say in it. So the button is looked up once the question is up, and given the key.

use crate::{App, modal};
use dispatch2::DispatchQueue;
use objc2::{rc::Retained, runtime::AnyObject};
use objc2_app_kit::{NSButton, NSView};
use objc2_foundation::NSString;
use slint::ComponentHandle;

const ESCAPE: &str = "\u{1b}";

/// Called right before a question over the main window: the question holds the app until it is answered, and the
/// system's queue goes on meanwhile. The toolkit's timers do not.
pub fn answers_with(no: &str) {
    let no = no.to_string();
    DispatchQueue::main().exec_async(move || {
        let given = crate::actions::main_window().is_some_and(|app| give(&app, &no));
        if !given {
            log::warn!("a question has no button for Escape");
        }
    });
}

fn give(app: &App, no: &str) -> bool {
    let question = modal::native_window(app.window()).and_then(|window| window.attachedSheet());
    let button = question.and_then(|question| question.contentView()).and_then(|view| button_in(&view, no));
    if let Some(button) = &button {
        button.setKeyEquivalent(&NSString::from_str(ESCAPE));
    }
    button.is_some()
}

fn button_in(view: &NSView, title: &str) -> Option<Retained<NSButton>> {
    view.subviews().iter().find_map(|inner| {
        let object: &AnyObject = &inner;
        object
            .downcast_ref::<NSButton>()
            .filter(|button| button.title().to_string() == title)
            .map(objc2::Message::retain)
            .or_else(|| button_in(&inner, title))
    })
}
