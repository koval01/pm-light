//! The system's notification centre, which tells its delegate of a press at once. The library that shows notifications
//! elsewhere speaks to the centre before this one, where a press is learned of only by asking again and again.
//!
//! The account's slot goes with a notification as its thread, by which the system also groups what lies in the centre.

#![expect(unsafe_code, reason = "a debt, counted in tests/structure.rs: a delegate is an Objective-C class of our own")]

use crate::{App, accounts, guard};
use block2::{DynBlock, RcBlock};
use objc2::{
    AnyThread, define_class, msg_send,
    rc::Retained,
    runtime::{NSObject, NSObjectProtocol, ProtocolObject},
};
use objc2_foundation::{NSError, NSString};
use objc2_user_notifications::{
    UNMutableNotificationContent, UNNotification, UNNotificationPresentationOptions, UNNotificationRequest,
    UNNotificationResponse, UNUserNotificationCenter, UNUserNotificationCenterDelegate,
};
use slint::{ComponentHandle, Weak};
use std::{
    cell::RefCell,
    sync::OnceLock,
    time::{SystemTime, UNIX_EPOCH},
};

static WINDOW: OnceLock<Weak<App>> = OnceLock::new();

thread_local! {
    /// The centre holds its delegate weakly.
    static KEPT: RefCell<Option<Retained<Presses>>> = const { RefCell::new(None) };
}

define_class!(
    // SAFETY: `NSObject` asks nothing of what is made from it, and `Presses` does not implement `Drop`.
    #[unsafe(super(NSObject))]
    #[name = "PMLightNotificationPresses"]
    struct Presses;

    // SAFETY: the protocol asks for nothing beyond what `NSObject` does.
    unsafe impl NSObjectProtocol for Presses {}

    // SAFETY: both methods have the names and types the protocol gives them, and call their handler once.
    unsafe impl UNUserNotificationCenterDelegate for Presses {
        #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
        fn will_present(
            &self,
            _: &UNUserNotificationCenter,
            _: &UNNotification,
            handler: &DynBlock<dyn Fn(UNNotificationPresentationOptions)>,
        ) {
            // The app has decided already: left to itself the system shows nothing while the window is in front.
            handler.call((UNNotificationPresentationOptions::Banner | UNNotificationPresentationOptions::List,));
        }

        #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
        fn did_receive(
            &self,
            _: &UNUserNotificationCenter,
            response: &UNNotificationResponse,
            handler: &DynBlock<dyn Fn()>,
        ) {
            guard::contain("a notification", || {
                log::info!("a notification was pressed");
                if let (Some(app), Some(slot)) = (WINDOW.get(), slot_of(&response.notification().request())) {
                    accounts::open_announced(app, slot);
                }
            });
            handler.call(());
        }
    }
);

impl Presses {
    fn new() -> Retained<Self> {
        let made = Self::alloc().set_ivars(());
        // Safety: `init` is `NSObject`'s own, which takes nothing and gives the object back.
        // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage
        unsafe { msg_send![super(made), init] }
    }
}

/// Before the app has started whole, for a press may be what starts it. Only from a bundle: the centre ends any other
/// program that asks for it.
pub fn listen(app: &App) {
    let _ = WINDOW.set(app.as_weak());
    let presses = Presses::new();
    UNUserNotificationCenter::currentNotificationCenter().setDelegate(Some(ProtocolObject::from_ref(&*presses)));
    KEPT.set(Some(presses));
}

/// Without a slot there is one account alone, and a press only brings the app forward, as the system does by itself.
fn request(title: &str, body: &str, slot: Option<&str>) -> Retained<UNNotificationRequest> {
    let content = UNMutableNotificationContent::new();
    content.setTitle(&NSString::from_str(title));
    content.setBody(&NSString::from_str(body));
    if let Some(slot) = slot {
        content.setThreadIdentifier(&NSString::from_str(slot));
    }
    // One of the same name would take the place of the one before it, and its count with it.
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
    UNNotificationRequest::requestWithIdentifier_content_trigger(&NSString::from_str(&now.to_string()), &content, None)
}

fn slot_of(request: &UNNotificationRequest) -> Option<String> {
    let slot = request.content().threadIdentifier().to_string();
    (!slot.is_empty()).then_some(slot)
}

pub fn show(title: &str, body: &str, slot: Option<&str>) {
    let answered = RcBlock::new(|error: *mut NSError| {
        if error.is_null() {
            log::debug!("the system took a notification");
        } else {
            log::warn!("could not show a notification");
        }
    });
    UNUserNotificationCenter::currentNotificationCenter()
        .addNotificationRequest_withCompletionHandler(&request(title, body, slot), Some(&answered));
}

#[cfg(test)]
mod tests;
