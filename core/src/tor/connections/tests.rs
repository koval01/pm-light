use super::*;
use crate::test_server::{redirecting, serve};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

/// Connections that count how often they are made, each a client that follows no redirect, and Tor's count of cuts.
fn counted() -> (Connections, Arc<AtomicUsize>, watch::Sender<u64>) {
    let (cut, cuts) = watch::channel(0);
    let made = Arc::new(AtomicUsize::new(0));
    let count = made.clone();
    let build = move || {
        count.fetch_add(1, Ordering::Relaxed);
        Ok(reqwest::Client::builder().no_proxy().redirect(reqwest::redirect::Policy::none()).build()?)
    };
    let first = build().unwrap();
    (Connections { build: Box::new(build), current: Mutex::new((0, first)), cuts: Some(cuts) }, made, cut)
}

#[test]
fn a_client_is_made_again_only_after_a_cut() {
    let (connections, made, cut) = counted();
    connections.client();
    connections.client();
    assert_eq!(made.load(Ordering::Relaxed), 1, "made again with no cut");
    cut.send(1).unwrap();
    connections.client();
    assert_eq!(made.load(Ordering::Relaxed), 2, "a cut left the old connections in use");
    connections.client();
    assert_eq!(made.load(Ordering::Relaxed), 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_client_given_is_the_one_that_was_made() {
    let (connections, _, cut) = counted();
    let elsewhere = serve(|_, _| Some((200, "{}")));
    let sending = redirecting(&elsewhere);
    for _ in 0..2 {
        let answer = connections.client().get(&sending.base).send().await.unwrap();
        assert_eq!(answer.status().as_u16(), 307);
        cut.send(1).unwrap();
    }
    assert!(elsewhere.seen.lock().is_empty(), "a client other than the one made was given");
}
