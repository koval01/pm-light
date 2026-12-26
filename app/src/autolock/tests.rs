use super::*;
use parking_lot::Mutex;
use pm_light_core::{
    AuthStep, Service, SessionStore,
    accounts::{Keeper, Known},
};
use std::sync::Arc;

const MINUTE: Duration = Duration::from_secs(60);

#[test]
fn a_focused_window_stays_open_while_someone_uses_it() {
    assert!(!is_due(5, None, Duration::ZERO, Some(4 * MINUTE)));
    assert!(!is_due(5, None, Duration::ZERO, None));
}

#[test]
fn a_focused_window_left_alone_locks() {
    assert!(is_due(5, None, Duration::ZERO, Some(5 * MINUTE)));
    assert!(is_due(5, None, Duration::ZERO, Some(60 * MINUTE)));
}

#[test]
fn a_long_sleep_locks_even_a_focused_window() {
    assert!(is_due(5, None, 6 * MINUTE, Some(Duration::ZERO)));
}

#[test]
fn nothing_locks_when_the_setting_is_off() {
    assert!(!is_due(0, Some(600 * MINUTE), 600 * MINUTE, Some(600 * MINUTE)));
}

#[test]
fn leaving_the_window_counts() {
    assert!(is_due(5, Some(5 * MINUTE), Duration::ZERO, Some(Duration::ZERO)));
    assert!(!is_due(5, Some(4 * MINUTE), Duration::ZERO, Some(Duration::ZERO)));
}

#[test]
fn a_late_beat_is_time_asleep_and_an_ordinary_one_is_not() {
    assert_eq!(slept(BEAT), Duration::ZERO);
    assert_eq!(slept(WAKE_GAP), WAKE_GAP);
}

/// Without the containment the first panic would be the last beat, and the app would never lock itself again.
#[test]
fn a_beat_that_panics_is_not_the_last() {
    let (tell, told) = std::sync::mpsc::channel();
    let beats = std::sync::atomic::AtomicU32::new(0);
    at_every(Duration::from_millis(1), move |asleep| {
        let beat = beats.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let _ = tell.send((beat, asleep));
        assert!(beat != 0, "the first beat panics on purpose");
    })
    .unwrap();
    for wanted in 0..3 {
        let (beat, asleep) = told.recv_timeout(MINUTE).expect("the lock stopped looking");
        assert_eq!((beat, asleep), (wanted, Duration::ZERO));
    }
}

struct Kept(Mutex<Option<String>>);

impl SessionStore for Kept {
    fn load(&self) -> Option<String> {
        self.0.lock().clone()
    }
    fn save(&self, value: &str) {
        *self.0.lock() = Some(value.to_string());
    }
    fn clear(&self) {
        *self.0.lock() = None;
    }
}

struct One;

impl Keeper for One {
    fn load(&self) -> pm_light_core::Result<Option<Known>> {
        Ok(None)
    }
    fn save(&self, _: &Known) {}
}

/// The account on screen was asked whether it is open, and with Proton silent it is not: the app never locked, and the
/// way to the other accounts stood open beside it.
#[test]
fn an_app_waiting_for_proton_locks_too() {
    let session = r#"{"session":{"uid":"u","accessToken":"a","refreshToken":"r","passwordMode":1},"keySecret":"a2V5"}"#;
    let store = Arc::new(Kept(Mutex::new(Some(session.to_string()))));
    let make = Box::new(move |_: &str| Service::new("http://127.0.0.1:9", store.clone(), Box::new(|_| {})).unwrap());
    let accounts: &'static Accounts = Box::leak(Box::new(Accounts::new(Arc::new(One), make)));
    let runtime = tokio::runtime::Builder::new_multi_thread().enable_all().build().unwrap();
    let step = runtime.block_on(accounts.open().reopen());
    assert!(matches!(step, AuthStep::Waiting { .. }), "{step:?}");
    runtime.block_on(accounts.open().set_app_password("1234")).unwrap();
    assert!(accounts.open().lock_key().is_some() && !accounts.open().is_signed_in());
    // The computer that runs this may have been left alone for longer than that itself.
    crate::idle::touched();
    check(accounts, &Weak::default(), 5, 4 * MINUTE);
    assert!(accounts.open().lock_key().is_some(), "locked before its time");
    check(accounts, &Weak::default(), 5, 5 * MINUTE);
    assert!(accounts.open().lock_key().is_none(), "left alone, and still open");
}
