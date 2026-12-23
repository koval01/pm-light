//! Says how many, never from whom or what: a notification is visible on the lock screen. With several accounts it also
//! says in which of them.

mod pressed;

use crate::{App, Words, preferences};
use slint::{ComponentHandle, winit_030::WinitWindowAccessor};

#[cfg(any(target_os = "macos", target_os = "windows"))]
use crate::guard::IDENTIFIER;

/// The system said no to notifications and badges: the count on the Dock and the notifications are not seen until
/// the person allows them in the system's settings, which the app's settings then point to.
static REFUSED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn refused_by_the_system() -> bool {
    REFUSED.load(std::sync::atomic::Ordering::Relaxed)
}

#[cfg(target_os = "macos")]
pub fn prepare(app: &App) {
    let _ = notify_rust::set_application(IDENTIFIER);
    if in_a_bundle() {
        pressed::macos::listen(app);
        ask_for_badges();
    }
}

/// A program outside a bundle can still carry an identifier, from its signature: what counts is the folder it runs
/// from. The bare program in target/native ended at its start on asking the notification centre.
#[cfg(target_os = "macos")]
fn in_a_bundle() -> bool {
    is_bundled(&objc2_foundation::NSBundle::mainBundle().bundlePath().to_string())
}

/// Whether the program runs from an app bundle, the only place the system's notification centre takes it from.
#[cfg(any(target_os = "macos", test))]
fn is_bundled(path: &str) -> bool {
    std::path::Path::new(path).extension().is_some_and(|extension| extension.eq_ignore_ascii_case("app"))
}

/// The system shows an app's Dock badge only once the app has asked for notifications with badges: before, the
/// number was set and never seen. A program outside a bundle has no place among the system's apps, and asking from
/// one ends it, so only the bundle asks.
#[cfg(target_os = "macos")]
fn ask_for_badges() {
    use objc2_foundation::NSError;
    use objc2_user_notifications::{UNAuthorizationOptions, UNUserNotificationCenter};

    let answered = block2::RcBlock::new(|granted: objc2::runtime::Bool, _error: *mut NSError| {
        log::info!("notifications and badges: {}", if granted.as_bool() { "allowed" } else { "not allowed" });
        REFUSED.store(!granted.as_bool(), std::sync::atomic::Ordering::Relaxed);
    });
    let options = UNAuthorizationOptions::Badge | UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound;
    UNUserNotificationCenter::currentNotificationCenter()
        .requestAuthorizationWithOptions_completionHandler(options, &answered);
}

#[cfg(target_os = "windows")]
pub fn prepare(_app: &App) {
    // A package has a name of its own with Windows, and one set over it would be another program's.
    if !crate::startup::package::is_ours() {
        windows::register();
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub const fn prepare(_app: &App) {}

/// Windows shows a notification under the name an app id is registered with. With none, it comes
/// from PowerShell, or does not show at all. The Store's package registers it; without one the
/// app does, for this user only, under `HKCU\Software\Classes\AppUserModelId`.
#[cfg(target_os = "windows")]
mod windows {
    use super::IDENTIFIER;
    use windows_registry::CURRENT_USER;
    use windows_sys::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;

    const NAME: &str = "PM Light";

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn register() {
        let id = wide(IDENTIFIER);
        // Safety: the string is terminated and outlives the call, which copies it.
        // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage
        if unsafe { SetCurrentProcessExplicitAppUserModelID(id.as_ptr()) } < 0 {
            log::warn!("the app id was not taken");
        }
        let named = CURRENT_USER
            .create(format!("Software\\Classes\\AppUserModelId\\{IDENTIFIER}"))
            .and_then(|key| key.set_string("DisplayName", NAME));
        // The HRESULT alone: a number, never the error's text.
        if let Some(code) = named.err().map(|error| error.code().0) {
            log::warn!("the app's name could not be registered: {code:#010x}");
        }
    }
}

fn focused(app: &App) -> bool {
    app.window().with_winit_window(slint::winit_030::winit::window::Window::has_focus).unwrap_or(false)
}

/// The account a notification is about, where there are several.
pub struct Whose {
    pub slot: String,
    pub email: String,
}

/// The title, with the account's address where there are several. It is the person's own, and nobody else is named.
fn title_for(title: &str, whose: Option<&Whose>) -> String {
    match whose {
        Some(whose) if !whose.email.is_empty() => format!("{title}: {}", whose.email),
        _ => title.to_string(),
    }
}

/// New mail in the account on screen, which the person sees come in while they look at the window.
pub fn announce(app: &App, count: u64) {
    log::debug!("new mail: {count}");
    if !focused(app) {
        tell(app, count, crate::accounts::told_apart());
    }
}

/// New mail in an account that is not on screen: the window, looked at or not, does not show it.
pub fn announce_beside(app: &App, count: u64, whose: Whose) {
    log::debug!("new mail in an account not on screen: {count}");
    tell(app, count, Some(whose));
}

fn tell(app: &App, count: u64, whose: Option<Whose>) {
    if !preferences::get().notifications {
        return;
    }
    let words = app.global::<Words>();
    let title = title_for(&words.get_notify_title(), whose.as_ref());
    let body = words.invoke_notify_body(count.to_string().into()).to_string();
    let mut notification = notify_rust::Notification::new();
    notification.summary(&title).body(&body);
    #[cfg(target_os = "windows")]
    notification.app_id(&crate::startup::package::app_id().unwrap_or_else(|| IDENTIFIER.to_string()));
    pressed::show(app, notification, whose);
}

#[cfg(test)]
mod tests;
