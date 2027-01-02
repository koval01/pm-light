//! The letter is the program's own, so these take turns. Nobody is signed in: every save fails, before any request.

use super::{super::leaving::close_once_kept, *};
use crate::recipients::People;
use pm_light_core::{SessionStore, compose};

static TURNS: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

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
    Service::undecided(pm_light_core::PROTON_API, Arc::new(Nothing), Box::new(|_| {}))
}

fn write(draft_id: Option<&str>, changed: bool) {
    let state = ComposeState { draft_id: draft_id.map(Into::into), ..compose::compose_prepared(&[], "", "") };
    *DRAFT.lock() = Some(Draft { state, people: People::new("", "", ""), changed, over: false });
}

/// Lets what was spawned run until it waits for something.
async fn others_run() {
    for _ in 0..10 {
        tokio::task::yield_now().await;
    }
}

#[tokio::test]
async fn a_letter_that_could_not_be_saved_stays_open() {
    let _turn = TURNS.lock().await;
    write(None, true);
    close_once_kept(service()).await;
    assert_eq!(writing(|draft| draft.changed), Some(true), "closed, and what was written is gone");
}

/// A save marks the letter as saved when it begins. Closed in that moment, the letter was gone when the save failed.
#[tokio::test]
async fn a_letter_closed_during_a_save_that_fails_stays_open() {
    let _turn = TURNS.lock().await;
    write(None, false);
    let running = SAVING.lock().await;
    let closing = tokio::spawn(close_once_kept(service()));
    others_run().await;
    assert!(writing(|_| ()).is_some(), "closed before the save was over");
    writing(|draft| draft.changed = true);
    drop(running);
    closing.await.unwrap();
    assert_eq!(writing(|draft| draft.changed), Some(true), "closed, and what was written is gone");
}

#[tokio::test]
async fn a_letter_with_nothing_left_to_save_closes() {
    let _turn = TURNS.lock().await;
    write(Some("draft"), false);
    close_once_kept(service()).await;
    assert!(writing(|_| ()).is_none());
    assert!(end(|_| ()).is_none(), "it is over once");
}

/// Thrown away while its first save ran, a letter had no draft to delete yet, and the save then left one at Proton.
#[tokio::test]
async fn a_letter_is_thrown_away_only_once_its_save_is_over() {
    let _turn = TURNS.lock().await;
    write(None, false);
    let running = SAVING.lock().await;
    let discarding = tokio::spawn(discard(service()));
    others_run().await;
    assert!(writing(|_| ()).is_some(), "thrown away without the draft the save makes");
    drop(running);
    discarding.await.unwrap();
    assert!(writing(|_| ()).is_none());
}

#[tokio::test]
async fn nothing_is_saved_or_sent_of_a_letter_that_is_over() {
    let _turn = TURNS.lock().await;
    write(None, true);
    end(|_| ());
    save(service()).await;
    let state = compose::compose_prepared(&[], "", "");
    send(service(), state, SendOptions::default()).await;
    assert_eq!(DRAFT.lock().as_ref().map(|draft| draft.changed), Some(true), "it was saved once more");
}
