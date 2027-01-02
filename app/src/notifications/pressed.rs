//! A notification pressed opens the account it is about.
//!
//! On macOS the system's notification centre tells of it (`macos`): the library learns of a press there only by asking
//! the system twice a second, on the window's thread, for as long as the notification lies in the centre.

#[cfg(target_os = "macos")]
pub mod macos;

use super::Whose;
use crate::App;
use notify_rust::Notification;

#[cfg(target_os = "macos")]
pub fn show(_app: &App, notification: Notification, whose: Option<Whose>) {
    if super::in_a_bundle() {
        let slot = whose.map(|whose| whose.slot);
        macos::show(&notification.summary, &notification.body, slot.as_deref());
    } else {
        show_only(notification);
    }
}

/// Off the window's thread: on some systems this waits for the notification to be delivered.
fn show_only(notification: Notification) {
    tokio::task::spawn_blocking(move || match notification.show() {
        Ok(_) => log::debug!("the system took a notification"),
        Err(_) => log::warn!("could not show a notification"),
    });
}

#[cfg(not(target_os = "macos"))]
pub fn show(app: &App, notification: Notification, whose: Option<Whose>) {
    let (Some(whose), Some(place)) = (whose, places::Place::take()) else { return show_only(notification) };
    // Linux tells of a press only where there is something to press: this one is the notification itself.
    #[cfg(target_os = "linux")]
    let notification = {
        let mut notification = notification;
        notification.action("default", "");
        notification
    };
    let app = slint::ComponentHandle::as_weak(app);
    // A thread of its own, which quitting does not wait for as it does for the runtime's.
    let spawned = std::thread::Builder::new().name("notification".to_string()).spawn(move || {
        crate::guard::contain("a notification", || wait(&app, &notification, whose));
        drop(place);
    });
    if spawned.is_err() {
        log::warn!("no thread for a notification");
    }
}

#[cfg(not(target_os = "macos"))]
fn wait(app: &slint::Weak<App>, notification: &Notification, whose: Whose) {
    let Ok(shown) = notification.show() else {
        log::warn!("could not show a notification");
        return;
    };
    log::debug!("the system took a notification");
    let _ = shown.wait_for_response(|response: &notify_rust::NotificationResponse| {
        if response.is_default_action() {
            log::info!("a notification was pressed");
            crate::accounts::open_announced(app, whose.slot);
        }
    });
}

/// A thread waits for each notification until it is pressed or goes, so only a few are waited for at once.
#[cfg(any(not(target_os = "macos"), test))]
mod places {
    use std::sync::atomic::{AtomicUsize, Ordering};

    const MOST: usize = 4;

    static TAKEN: AtomicUsize = AtomicUsize::new(0);

    /// Free again once dropped.
    pub struct Place;

    impl Place {
        pub fn take() -> Option<Self> {
            let one_more = |taken: usize| (taken < MOST).then_some(taken + 1);
            TAKEN.try_update(Ordering::SeqCst, Ordering::SeqCst, one_more).ok().map(|_| Self)
        }
    }

    impl Drop for Place {
        fn drop(&mut self) {
            TAKEN.fetch_sub(1, Ordering::SeqCst);
        }
    }
}

#[cfg(test)]
mod tests;
