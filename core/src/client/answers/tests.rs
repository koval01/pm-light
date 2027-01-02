use super::*;
use crate::{
    client::tests::holding_a_session,
    test_server::{plain_client, serve_asking},
};

#[tokio::test(flavor = "multi_thread")]
async fn a_wait_longer_than_a_person_would_wait_is_refused() {
    for status in [429, 503] {
        for (asked, wait) in [("0", Some(0.0)), ("30", Some(30.0)), ("30.5", None), ("31", None), ("86400", None)] {
            let server = serve_asking(asked, move |_, _| Some((status, "")));
            let response = plain_client().build().unwrap().get(&server.base).send().await.unwrap();
            assert_eq!(wait_asked_for(&response), wait, "{status}, {asked} s");
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn only_an_answer_that_means_later_is_waited_on() {
    for status in [200, 401, 409, 500] {
        let server = serve_asking("0", move |_, _| Some((status, "")));
        let response = plain_client().build().unwrap().get(&server.base).send().await.unwrap();
        assert_eq!(wait_asked_for(&response), None, "{status}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_request_asked_to_wait_too_long_fails_at_once() {
    for status in [429, 503] {
        let server = serve_asking("31", move |_, _| Some((status, "")));
        let (client, _) = holding_a_session(&server.base);
        let failed = client.get::<Value>("/x").await;
        assert!(matches!(failed, Err(Error::Api { status: given, .. }) if given == status), "{failed:?}");
        assert_eq!(server.seen.lock().len(), 1);
    }
}
