//! The letter is the program's own, so these take turns. Nobody is signed in: every save fails, before any request.

use super::{super::leaving::close_once_kept, *};
use crate::recipients::People;
use pm_light_core::{SessionStore, compose, model::Attachment};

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
    Service::new("http://127.0.0.1:9", Arc::new(Nothing), Box::new(|_| {})).unwrap()
}

fn write(draft_id: Option<&str>, changed: bool) {
    let state = ComposeState { draft_id: draft_id.map(Into::into), ..compose::compose_prepared(&[], "", "") };
    *DRAFT.lock() = Some(Draft { state, people: People::new("", "", ""), changed, over: false, tries: Vec::new() });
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

/// A try of the letter as it stands, whose answer never came.
fn tried(options: SendOptions) {
    writing(|draft| draft.tries.push((draft.state.clone(), options)));
}

fn with_password() -> SendOptions {
    SendOptions { password: Some("1234".into()), ..Default::default() }
}

#[tokio::test]
async fn the_very_letter_that_went_is_over() {
    let _turn = TURNS.lock().await;
    for chosen in [None, Some(SendOptions::default())] {
        write(Some("draft"), false);
        tried(SendOptions::default());
        tried(SendOptions::default());
        assert!(went_before(&service(), chosen.as_ref()).await.unwrap());
        assert!(writing(|_| ()).is_none(), "it asks to be sent once more");
    }
}

/// Said to be sent, what was written since would be gone, and a password chosen since would be believed in.
#[tokio::test]
async fn another_letter_than_the_one_that_went_stays_as_a_new_draft() {
    let _turn = TURNS.lock().await;
    let changes: [(&str, fn(), SendOptions); 4] = [
        (
            "words written since",
            || {
                writing(|draft| draft.state.body = "more".into());
            },
            SendOptions::default(),
        ),
        ("a password chosen since", || (), with_password()),
        (
            "no try from here",
            || {
                writing(|draft| draft.tries.clear());
            },
            SendOptions::default(),
        ),
        ("a try between that was another", || tried(with_password()), SendOptions::default()),
    ];
    for (what, change, chosen) in changes {
        write(Some("draft"), false);
        tried(SendOptions::default());
        change();
        assert!(!went_before(&service(), Some(&chosen)).await.unwrap(), "{what}");
        let now = writing(|draft| (draft.state.draft_id.clone(), draft.changed, draft.tries.len()));
        assert_eq!(now, Some((None, true, 0)), "{what}: it is saved as a draft of its own");
    }
}

#[tokio::test]
async fn a_new_draft_is_not_begun_without_the_files_of_the_first() {
    let _turn = TURNS.lock().await;
    write(Some("draft"), false);
    let file = Attachment {
        id: "file".into(),
        name: "1.txt".into(),
        size: 1,
        mime: String::new(),
        key_packets: String::new(),
        signed: true,
        signature: None,
        inline: false,
        content_id: None,
        previewable: false,
    };
    writing(|draft| draft.state.existing.push(file));
    assert!(went_before(&service(), None).await.is_err(), "the files cannot be read here");
    let now = writing(|draft| (draft.state.draft_id.clone(), draft.state.existing.len()));
    assert_eq!(now, Some((Some("draft".into()), 1)), "the letter is as it was, to be tried again");
}
