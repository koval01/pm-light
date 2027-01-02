use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use tokio::time::timeout;

/// The door of the app's own clients, with no Tor behind it and nobody to let in: it greets, and refuses later.
async fn greeted(stream: TcpStream) -> Result<()> {
    handle(stream, &Weak::new(), &[]).await
}

/// Well under the door's own limit for a client that does not finish asking.
const SOON: Duration = Duration::from_secs(3);

/// A system with no files left to give refuses at once, and the door does not ask again in a circle without a pause.
#[tokio::test]
async fn a_refused_connection_is_not_asked_for_again_at_once() {
    let asked = AtomicUsize::new(0);
    let accept = || {
        asked.fetch_add(1, Ordering::Relaxed);
        std::future::ready(Err(io::Error::other("no files left")))
    };
    let serving = serve_from(accept, greeted);
    assert!(timeout(REFUSED_PAUSE * 5 / 2, serving).await.is_err(), "the door closed for good");
    let asked = asked.load(Ordering::Relaxed);
    assert!((2..=3).contains(&asked), "asked {asked} times");
}

/// A connection said to come from another machine is closed without a word, whatever the bind says.
#[tokio::test(flavor = "multi_thread")]
async fn a_connection_from_elsewhere_is_closed_unanswered() {
    for (peer, answered) in [("192.0.2.1:1", false), ("127.0.0.1:1", true)] {
        let (address, listener) = listen().await.unwrap();
        let mut stream = TcpStream::connect(address).await.unwrap();
        stream.write_all(&[5, 1, 0]).await.unwrap();
        let (taken, _) = listener.accept().await.unwrap();
        let mut taken = Some((taken, peer.parse().unwrap()));
        let accept = move || {
            let next = taken.take();
            async move {
                match next {
                    Some(next) => Ok(next),
                    None => std::future::pending().await,
                }
            }
        };
        let door = tokio::spawn(serve_from(accept, greeted));
        let mut answer = [0_u8; 2];
        let greeted = timeout(SOON, stream.read_exact(&mut answer)).await.expect("neither answered nor closed");
        assert_eq!(greeted.is_ok(), answered, "{peer}");
        door.abort();
    }
}

/// No more than so many connections at once are taken, and a place that gets free goes to the next one.
#[tokio::test(flavor = "multi_thread")]
async fn a_connection_past_the_most_waits_for_a_place() {
    async fn greet(address: SocketAddr) -> TcpStream {
        let mut stream = TcpStream::connect(address).await.unwrap();
        stream.write_all(&[5, 1, 0]).await.unwrap();
        stream
    }
    let (address, listener) = listen().await.unwrap();
    let door = tokio::spawn(serve(listener, Weak::new(), Vec::new()));
    let mut answer = [0_u8; 2];
    let mut open = Vec::new();
    for _ in 0..MOST_OPEN {
        let mut stream = greet(address).await;
        timeout(SOON, stream.read_exact(&mut answer)).await.unwrap().unwrap();
        open.push(stream);
    }
    let mut waiting = greet(address).await;
    let early = timeout(Duration::from_millis(300), waiting.read_exact(&mut answer)).await;
    assert!(early.is_err(), "one more than the most was let in");
    drop(open.pop());
    timeout(SOON, waiting.read_exact(&mut answer)).await.expect("a free place was not given on").unwrap();
    door.abort();
}
