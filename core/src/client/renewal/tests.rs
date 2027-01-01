use super::*;
use crate::{
    client::tests::holding_a_session,
    test_server::{Server, script, serve, serve_whole},
};
use parking_lot::Mutex;
use serde_json::Value;
use std::{sync::Arc, time::Duration};

const REFUSED: &str = r#"{"Code":10013,"Error":"Invalid refresh token"}"#;
const NEW_TOKENS: &str = r#"{"Code":1000,"AccessToken":"new-access","RefreshToken":"new-refresh","UID":"uid"}"#;
const FINE: &str = r#"{"Code":1000}"#;
const SETTINGS: &str = "/core/v4/settings";

type Changes = Arc<Mutex<Vec<String>>>;

fn of_another_account() -> Session {
    Session {
        uid: "other".into(),
        access_token: "other-access".into(),
        refresh_token: "other-refresh".into(),
        password_mode: 1,
    }
}

fn uid_held(client: &Client) -> Option<String> {
    client.session().map(|session| session.uid.clone())
}

/// A client holding a session, and a Proton that gives `answers` in turn. While answer number `at` is on its way,
/// `meanwhile` happens to the client.
fn with_something_meanwhile(
    answers: &'static [(u16, &'static str)],
    at: usize,
    meanwhile: fn(&Client),
) -> (Arc<Client>, Changes, Server) {
    let holder: Arc<Mutex<Option<Arc<Client>>>> = Arc::default();
    let held = holder.clone();
    let server = serve(move |_, index| {
        if index == at {
            meanwhile(held.lock().as_ref().unwrap());
        }
        answers.get(index).copied()
    });
    let (client, changes) = holding_a_session(&server.base);
    *holder.lock() = Some(client.clone());
    (client, changes, server)
}

#[tokio::test(flavor = "multi_thread")]
async fn new_tokens_of_one_account_never_replace_the_session_of_another() {
    let (client, changes, server) =
        with_something_meanwhile(&[(401, ""), (200, NEW_TOKENS), (200, FINE)], 1, |client| {
            client.set_session(Some(of_another_account()));
        });
    assert!(matches!(client.get::<Value>("/x").await, Err(Error::Cancelled)));
    assert_eq!(uid_held(&client).as_deref(), Some("other"));
    assert_eq!(*changes.lock(), ["renewed other-access"]);
    assert_eq!(server.seen.lock().len(), 2, "a request of one account was made again for another");
}

#[tokio::test(flavor = "multi_thread")]
async fn new_tokens_do_not_come_back_into_a_locked_process() {
    let (client, changes, server) =
        with_something_meanwhile(&[(401, ""), (200, NEW_TOKENS), (200, FINE)], 1, Client::drop_session);
    assert!(matches!(client.get::<Value>("/x").await, Err(Error::Cancelled)));
    assert!(client.session().is_none() && changes.lock().is_empty());
    assert_eq!(server.seen.lock().len(), 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_second_refusal_ends_only_the_session_it_is_about() {
    let (client, changes, _server) =
        with_something_meanwhile(&[(401, ""), (422, REFUSED), (422, REFUSED)], 2, |client| {
            client.set_session(Some(of_another_account()));
        });
    assert!(matches!(client.get::<Value>("/x").await, Err(Error::Cancelled)));
    assert_eq!(uid_held(&client).as_deref(), Some("other"));
    assert_eq!(*changes.lock(), ["renewed other-access"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn signing_out_during_the_second_refusal_is_not_read_as_one() {
    let (client, changes, _server) =
        with_something_meanwhile(&[(401, ""), (422, REFUSED), (422, REFUSED)], 2, |client| client.set_leaving(true));
    assert!(matches!(client.get::<Value>("/x").await, Err(Error::Cancelled)));
    assert!(changes.lock().is_empty());
}

/// Proton would refuse a sign-out with an expired token, and the session would stay open there.
#[tokio::test(flavor = "multi_thread")]
async fn signing_out_with_an_expired_token_renews_it_first() {
    let server = script(&[(401, ""), (200, NEW_TOKENS), (200, FINE)]);
    let (client, _) = holding_a_session(&server.base);
    client.set_leaving(true);
    assert!(client.act(Method::DELETE, "/auth/v4").await.is_ok());
    assert_eq!(*server.seen.lock(), ["/auth/v4", REFRESH_PATH, "/auth/v4"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_change_asked_by_one_account_is_not_made_in_another() {
    let (client, _, server) = with_something_meanwhile(&[(429, ""), (200, FINE)], 0, |client| {
        client.set_session(Some(of_another_account()));
    });
    assert!(matches!(client.act(Method::PUT, SETTINGS).await, Err(Error::Cancelled)));
    assert_eq!(server.seen.lock().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_refusal_of_one_account_is_no_reason_to_ask_for_another() {
    let (client, _, server) = with_something_meanwhile(&[(401, ""), (200, FINE)], 0, |client| {
        client.set_session(Some(of_another_account()));
    });
    assert!(matches!(client.act(Method::PUT, SETTINGS).await, Err(Error::Cancelled)));
    assert_eq!(server.seen.lock().len(), 1);
}

/// A logo is waited for only briefly, and the wait may end while its request renews the tokens.
#[tokio::test(flavor = "multi_thread")]
async fn a_request_given_up_midway_does_not_lose_the_new_tokens() {
    let server = serve(|path, _| {
        Some(if path == REFRESH_PATH {
            std::thread::sleep(Duration::from_millis(300));
            (200, NEW_TOKENS)
        } else {
            (401, "")
        })
    });
    let (client, changes) = holding_a_session(&server.base);
    let given_up = async {
        while server.seen.lock().len() < 2 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    tokio::select! {
        _ = client.get::<Value>("/x") => panic!("the request was to be given up before its answer"),
        () = given_up => {}
    }
    for _ in 0..200 {
        if !changes.lock().is_empty() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(*changes.lock(), ["renewed new-access"]);
    assert_eq!(client.session().unwrap().refresh_token, "new-refresh");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_token_that_expires_during_a_rate_limit_is_renewed() {
    let server = script(&[(429, ""), (401, ""), (200, NEW_TOKENS), (200, FINE)]);
    let (client, _) = holding_a_session(&server.base);
    assert!(client.get::<Value>("/x").await.is_ok());
    assert_eq!(*server.seen.lock(), ["/x", "/x", REFRESH_PATH, "/x"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn each_reason_to_ask_again_counts_once() {
    for (answers, asked) in [
        (&[(429, ""), (503, ""), (200, FINE)][..], 2),
        (&[(401, ""), (200, NEW_TOKENS), (401, ""), (200, NEW_TOKENS), (200, FINE)][..], 3),
    ] {
        let server = script(answers);
        let (client, _) = holding_a_session(&server.base);
        assert!(client.get::<Value>("/x").await.is_err());
        assert_eq!(server.seen.lock().len(), asked);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_path_that_would_change_the_host_is_not_asked() {
    let server = serve(|_, _| Some((200, FINE)));
    let (client, _) = holding_a_session(&server.base);
    for path in ["@127.0.0.1/x", ".example.com/x", "0/x", "x", ""] {
        assert!(client.get::<Value>(path).await.is_err(), "{path}");
    }
    assert!(server.seen.lock().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_completed_challenge_goes_with_a_sign_in_and_nothing_else() {
    let heads: Arc<Mutex<Vec<String>>> = Arc::default();
    let record = heads.clone();
    let server = serve_whole(move |request, _| {
        record.lock().push(request.head.to_lowercase());
        Some((200, FINE))
    });
    let (client, _) = holding_a_session(&server.base);
    client.set_verification(&crate::error::HumanVerification {
        token: "solved".into(),
        methods: vec!["captcha".into()],
        web_url: String::new(),
    });
    let _: Value = client.post_unauthenticated("/auth/v4/info", json!({})).await.unwrap();
    let _: Value = client.get("/x").await.unwrap();
    let heads = heads.lock().clone();
    let (sign_in, other) = (heads.first().unwrap(), heads.get(1).unwrap());
    assert!(sign_in.contains("x-pm-human-verification-token: solved") && !sign_in.contains("authorization:"));
    assert!(other.contains("authorization: bearer access") && !other.contains("human-verification"));
}

#[tokio::test(flavor = "multi_thread")]
async fn answers_kept_for_one_account_are_not_given_to_another() {
    let server = serve(|_, _| Some((200, FINE)));
    let (client, _) = holding_a_session(&server.base);
    let _: Value = client.get(SETTINGS).await.unwrap();
    client.set_session(Some(of_another_account()));
    let _: Value = client.get(SETTINGS).await.unwrap();
    assert_eq!(server.seen.lock().len(), 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_answer_that_comes_after_a_change_of_account_is_not_kept() {
    let (client, _, _server) = with_something_meanwhile(&[(200, FINE)], 0, |client| {
        client.set_session(Some(of_another_account()));
    });
    let _ = client.get::<Value>(SETTINGS).await;
    assert!(client.kept.lock().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn an_answer_from_before_a_change_is_not_kept_after_it() {
    let server = serve(|_, index| {
        if index == 0 {
            std::thread::sleep(Duration::from_millis(200));
        }
        Some((200, FINE))
    });
    let (client, _) = holding_a_session(&server.base);
    let change = async {
        while server.seen.lock().is_empty() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        client.act(Method::PUT, "/core/v4/settings/weekstart").await
    };
    let (read, changed) = tokio::join!(client.get::<Value>(SETTINGS), change);
    assert!(read.is_ok() && changed.is_ok());
    assert!(client.kept.lock().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_page_in_place_of_an_answer_is_no_success() {
    for (body, accepted) in [("<html>busy</html>", false), (r#"{"Code":10"#, false), ("", true), (FINE, true)] {
        let server = serve(move |_, _| Some((200, body)));
        let (client, _) = holding_a_session(&server.base);
        assert_eq!(client.act(Method::PUT, "/x").await.is_ok(), accepted, "{body}");
    }
    // An error stays the error its status names.
    let server = script(&[(502, "<html>busy</html>")]);
    let (client, _) = holding_a_session(&server.base);
    assert!(matches!(client.act(Method::PUT, "/x").await, Err(Error::Api { status: 502, .. })));
}
