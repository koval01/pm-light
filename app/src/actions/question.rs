//! The system's question before something that matters, answered with yes or no.

#[cfg(target_os = "macos")]
mod escape;

use rfd::{MessageButtons, MessageDialog, MessageDialogResult, MessageLevel};
use slint::ComponentHandle;

pub(super) fn asked(level: MessageLevel, title: &str, text: &str, yes: &str, no: &str) -> bool {
    if crate::checks::refuses("a question to the person") {
        return false;
    }
    let window = super::main_window();
    let mut dialog = MessageDialog::new();
    // With a parent this is a sheet. Without one macOS shows it from another process, and the whole
    // program stops behind an alert that may not even be in front.
    if let Some(window) = &window {
        dialog = dialog.set_parent(&window.window().window_handle());
        #[cfg(target_os = "macos")]
        escape::answers_with(no);
    }
    let answer = dialog
        .set_level(level)
        .set_title(title)
        .set_description(text)
        .set_buttons(MessageButtons::OkCancelCustom(yes.to_string(), no.to_string()))
        .show();
    match answer {
        MessageDialogResult::Custom(chosen) => chosen == yes,
        MessageDialogResult::Ok => true,
        _ => false,
    }
}
