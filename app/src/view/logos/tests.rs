use crate::{App, view::publish};
use parking_lot::Mutex;
use pm_light_core::{
    PROTON_API, Service, SessionStore,
    model::MessageMeta,
    view::{Filters, ViewUpdate},
};
use slint::{
    ComponentHandle as _, EventLoopError, Model as _, PlatformError,
    platform::{
        EventLoopProxy, Platform, WindowAdapter,
        software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
    },
};
use std::{rc::Rc, sync::Arc, time::Duration};

/// What waits for the window's thread, which the test is.
static WAITING: Mutex<Vec<Box<dyn FnOnce() + Send>>> = Mutex::new(Vec::new());

struct Loop;

impl EventLoopProxy for Loop {
    fn quit_event_loop(&self) -> Result<(), EventLoopError> {
        Ok(())
    }
    fn invoke_from_event_loop(&self, event: Box<dyn FnOnce() + Send>) -> Result<(), EventLoopError> {
        WAITING.lock().push(event);
        Ok(())
    }
}

struct Headless;

impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        Ok(MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer))
    }
    fn new_event_loop_proxy(&self) -> Option<Box<dyn EventLoopProxy>> {
        Some(Box::new(Loop))
    }
}

struct Nothing;

impl SessionStore for Nothing {
    fn load(&self) -> Option<String> {
        None
    }
    fn save(&self, _: &str) {}
    fn clear(&self) {}
    fn load_attempts(&self) -> Option<String> {
        None
    }
    fn save_attempts(&self, _: &str) {}
    fn clear_attempts(&self) {}
}

fn service() -> Arc<Service> {
    Service::undecided(PROTON_API, Arc::new(Nothing), Box::new(|_| {}))
}

/// An address without a domain has no logo, and nobody is asked for it.
fn mail(id: &str) -> MessageMeta {
    serde_json::from_value(serde_json::json!({
        "id": id, "folder": "inbox", "from": {"email": "x"}, "to": [], "subject": "", "snippet": "", "date": 1000,
        "unread": true, "starred": false, "labels": [], "attachmentCount": 0, "conversationId": id,
    }))
    .expect("a mail")
}

fn list(rows: Vec<MessageMeta>) -> ViewUpdate {
    ViewUpdate {
        folder: "inbox".into(),
        category: None,
        filters: Filters::default(),
        selected: None,
        checked: Vec::new(),
        targets: Vec::new(),
        has_more: false,
        page_at: 0,
        pages: 0,
        loading: false,
        refreshing: false,
        updated_at: None,
        error: None,
        refused_targets: Vec::new(),
        total: 1,
        rows: Some(rows),
        added: Vec::new(),
        fresh: Vec::new(),
        changed: Vec::new(),
        removed: Vec::new(),
        counts: None,
    }
}

/// An answer that came before its row was lost, and the row kept its letters though its sender has a logo.
#[test]
fn a_picture_is_looked_for_once_its_row_stands() {
    slint::platform::set_platform(Box::new(Headless)).expect("one platform for this test");
    let app = App::new().expect("the window");
    let runtime = tokio::runtime::Builder::new_current_thread().enable_time().build().expect("a runtime");
    let _inside = runtime.enter();
    let window_turns = || {
        runtime.block_on(tokio::time::sleep(Duration::from_millis(200)));
        let waiting = std::mem::take(&mut *WAITING.lock());
        for event in waiting {
            event();
        }
        app.get_rows().iter().map(|row| row.logo_pending).collect::<Vec<_>>()
    };
    publish(&service(), &app.as_weak(), &list(vec![mail("a")]));
    assert_eq!(window_turns(), [true], "the picture was looked for before the row stood");
    assert_eq!(window_turns(), [false], "the answer did not reach the row");
}
