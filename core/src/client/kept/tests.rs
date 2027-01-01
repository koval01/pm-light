use super::*;
use crate::{client::tests::holding_a_session, test_server::serve};
use parking_lot::Mutex;
use serde_json::json;
use std::{sync::Arc, time::Duration};

const PATH: &str = "/core/v4/settings";

/// A client holding an answer to `PATH` that is `age` old, against a Proton that answers `status` with `body`.
fn holding_an_answer(age: Duration, status: u16, body: &'static str) -> (Arc<Client>, crate::test_server::Server) {
    let server = serve(move |_, _| Some((status, body)));
    let (client, _) = holding_a_session(&server.base);
    client.keep(PATH, &Ok(json!({"Kept": true})), &client.moment());
    client.kept.lock().get_mut(PATH).unwrap().at = Instant::now().checked_sub(age).unwrap();
    (client, server)
}

async fn settle() {
    tokio::time::sleep(Duration::from_millis(300)).await;
}

fn body_of(kept: Option<Kept>) -> Option<Value> {
    match kept? {
        Kept::Answer(body) => Some(body),
        Kept::NotInPlan { .. } => None,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_fresh_answer_is_given_and_nothing_is_asked() {
    let (client, server) = holding_an_answer(Duration::ZERO, 200, r#"{"Code":1000,"Kept":false}"#);
    assert_eq!(body_of(client.kept_answer(PATH)), Some(json!({"Kept": true})));
    settle().await;
    assert!(server.seen.lock().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn an_older_answer_is_given_and_renewed_behind_it() {
    let (client, server) = holding_an_answer(KEPT_ANSWER_FRESH * 2, 200, r#"{"Code":1000,"Kept":false}"#);
    assert_eq!(body_of(client.kept_answer(PATH)), Some(json!({"Kept": true})));
    settle().await;
    assert_eq!(*server.seen.lock(), [PATH]);
    assert_eq!(body_of(client.kept_answer(PATH)), Some(json!({"Code": 1000, "Kept": false})));
}

/// The quiet answer was on its way while a setting was changed and read anew.
#[tokio::test(flavor = "multi_thread")]
async fn a_late_renewal_does_not_replace_a_newer_answer() {
    let holder: Arc<Mutex<Option<Arc<Client>>>> = Arc::default();
    let held = holder.clone();
    let server = serve(move |_, _| {
        let client = held.lock().clone().unwrap();
        client.kept.lock().clear();
        client.keep(PATH, &Ok(json!({"Kept": "new"})), &client.moment());
        Some((200, r#"{"Code":1000,"Kept":"old"}"#))
    });
    let (client, _) = holding_a_session(&server.base);
    *holder.lock() = Some(client.clone());
    client.keep(PATH, &Ok(json!({"Kept": "old"})), &client.moment());
    client.kept.lock().get_mut(PATH).unwrap().at = Instant::now().checked_sub(KEPT_ANSWER_FRESH * 2).unwrap();
    assert_eq!(body_of(client.kept_answer(PATH)), Some(json!({"Kept": "old"})));
    settle().await;
    assert_eq!(*server.seen.lock(), [PATH]);
    assert_eq!(body_of(client.kept_answer(PATH)), Some(json!({"Kept": "new"})));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_refused_renewal_leaves_the_kept_answer() {
    let (client, server) = holding_an_answer(KEPT_ANSWER_FRESH * 2, 500, r#"{"Code":2500,"Kept":false}"#);
    client.kept_answer(PATH);
    settle().await;
    assert_eq!(server.seen.lock().len(), 1);
    assert_eq!(body_of(client.kept_answer(PATH)), Some(json!({"Kept": true})));
}

#[tokio::test(flavor = "multi_thread")]
async fn an_answer_past_its_hour_is_dropped() {
    let (client, _) = holding_an_answer(KEPT_ANSWER_OLDEST + Duration::from_secs(1), 200, r#"{"Code":1000}"#);
    assert!(client.kept_answer(PATH).is_none());
    assert!(client.kept.lock().get(PATH).is_none());
}
