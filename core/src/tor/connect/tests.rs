use super::*;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt, DuplexStream, duplex},
    sync::{mpsc, watch},
    task::JoinHandle,
    time::{Duration, Instant, timeout},
};

const SOON: Duration = Duration::from_secs(3);
const ROOM: usize = 64 * 1024;

/// The door with something in place of Tor: each connection it makes ends here, with the place it was asked for.
struct Door {
    client: DuplexStream,
    asked: mpsc::UnboundedReceiver<(String, u16)>,
    far: mpsc::UnboundedReceiver<DuplexStream>,
    cut: watch::Sender<u64>,
    serving: JoinHandle<Result<()>>,
}

fn door(reachable: bool) -> Door {
    let (client, stream) = duplex(ROOM);
    let (tell, asked) = mpsc::unbounded_channel();
    let (hand, far) = mpsc::unbounded_channel();
    let (cut, follow) = watch::channel(0);
    let serving = tokio::spawn(async move {
        handle(stream, &credentials("name", "word"), |host, port| {
            tell.send((host, port)).unwrap();
            let (near, end) = duplex(ROOM);
            hand.send(end).unwrap();
            let onward = (near, follow.clone());
            async move { if reachable { Ok(onward) } else { Err(Error::Network("no way".to_string())) } }
        })
        .await
    });
    Door { client, asked, far, cut, serving }
}

fn connect(place: &str, more: &str) -> String {
    format!("CONNECT {place} HTTP/1.1\r\nHost: {place}\r\n{more}\r\n")
}

fn with_password(place: &str) -> String {
    connect(place, &format!("Proxy-Authorization: Basic {}\r\n", credentials("name", "word")))
}

/// The head of the door's next answer.
async fn head(client: &mut DuplexStream) -> String {
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        let byte = timeout(SOON, client.read_u8()).await.expect("no answer");
        let Ok(byte) = byte else { break };
        head.push(byte);
    }
    String::from_utf8(head).unwrap()
}

/// What the door says to `request`, and where it then went.
async fn said(request: &str) -> (String, Option<(String, u16)>) {
    let mut door = door(true);
    door.client.write_all(request.as_bytes()).await.unwrap();
    let head = head(&mut door.client).await;
    (head, door.asked.try_recv().ok())
}

fn status(head: &str) -> Option<&str> {
    head.split(' ').nth(1)
}

/// An engine first asks without the password, hears that one is wanted, and asks again over the same connection.
#[tokio::test]
async fn the_password_is_asked_for_and_then_the_way_is_open() {
    let mut door = door(true);
    door.client.write_all(connect("verify.proton.me:443", "").as_bytes()).await.unwrap();
    let asks = head(&mut door.client).await;
    assert_eq!(status(&asks), Some("407"), "{asks}");
    assert!(asks.to_lowercase().contains("proxy-authenticate: basic realm="), "{asks}");
    assert!(asks.to_lowercase().contains("content-length: 0"), "{asks}");
    assert!(door.asked.try_recv().is_err(), "a way was made for someone without the password");
    // What comes along with the request belongs to the connection.
    let asking = with_password("verify.proton.me:443") + "hello";
    door.client.write_all(asking.as_bytes()).await.unwrap();
    assert_eq!(status(&head(&mut door.client).await), Some("200"));
    assert_eq!(door.asked.try_recv(), Ok(("verify.proton.me".to_string(), 443)));
    let mut far = door.far.recv().await.unwrap();
    let mut words = [0; 5];
    far.read_exact(&mut words).await.unwrap();
    assert_eq!(&words, b"hello");
    far.write_all(b"there").await.unwrap();
    door.client.read_exact(&mut words).await.unwrap();
    assert_eq!(&words, b"there");
}

#[tokio::test]
async fn a_wrong_password_opens_nothing() {
    let right = credentials("name", "word");
    let once = format!("Proxy-Authorization: Basic {right}\r\n");
    for wrong in [
        format!("Proxy-Authorization: Basic {}\r\n", credentials("name", "guess")),
        format!("Proxy-Authorization: Basic {}\r\n", credentials("other", "word")),
        format!("Proxy-Authorization: Basic {right}=\r\n"),
        format!("Proxy-Authorization: Digest {right}\r\n"),
        format!("Proxy-Authorization: {right}\r\n"),
        "Proxy-Authorization: Basic \r\n".to_string(),
        "Proxy-Authorization:\r\n".to_string(),
        // The password of a site is not the door's, and one given twice is none.
        format!("Authorization: Basic {right}\r\n"),
        once.repeat(2),
    ] {
        let (head, went) = said(&connect("verify.proton.me:443", &wrong)).await;
        assert_eq!((status(&head), went), (Some("407"), None), "{wrong}");
    }
}

#[tokio::test]
async fn the_word_basic_is_read_in_any_case() {
    let other = with_password("verify.proton.me:443").replace("Basic", "bAsIc");
    assert_eq!(status(&said(&other).await.0), Some("200"));
}

#[tokio::test]
async fn only_protons_hosts_are_reached_even_with_the_password() {
    for place in [
        "evil.example:443",
        "proton.me.evil.example:443",
        "verify.proton.me:80",
        "9.9.9.9:443",
        "127.0.0.1:443",
        "[::1]:443",
        "verify.proton.me@evil.example:443",
    ] {
        let (head, went) = said(&with_password(place)).await;
        assert!(matches!(status(&head), Some("400" | "403")), "{place}: {head}");
        assert_eq!(went, None, "{place}");
    }
}

#[tokio::test]
async fn nothing_but_connect_is_done() {
    for (method, place) in [("GET", "http://verify.proton.me:443/"), ("POST", "/"), ("OPTIONS", "*")] {
        let asking =
            with_password("verify.proton.me:443").replace("CONNECT verify.proton.me:443", &format!("{method} {place}"));
        let (head, went) = said(&asking).await;
        assert_eq!((status(&head), went), (Some("405"), None), "{method} {place}");
    }
    let (head, went) = said(&with_password("verify.proton.me")).await;
    assert_eq!((status(&head), went), (Some("400"), None), "a place without a port");
}

/// Without the password the door says nothing of where one may go.
#[tokio::test]
async fn the_password_comes_before_everything_else() {
    for asking in [connect("evil.example:443", ""), connect("verify.proton.me:443", "").replace("CONNECT", "GET")] {
        let (head, _) = said(&asking).await;
        assert!(matches!(status(&head), Some("407" | "400")), "{head}");
        assert!(!head.contains("403") && !head.contains("405"), "{head}");
    }
}

#[tokio::test]
async fn a_place_that_is_not_reached_is_said_so() {
    let mut door = door(false);
    door.client.write_all(with_password("verify.proton.me:443").as_bytes()).await.unwrap();
    assert_eq!(status(&head(&mut door.client).await), Some("502"));
}

#[tokio::test]
async fn a_connection_ends_with_its_circuit() {
    let mut door = door(true);
    door.client.write_all(with_password("verify.proton.me:443").as_bytes()).await.unwrap();
    assert_eq!(status(&head(&mut door.client).await), Some("200"));
    door.cut.send(1).unwrap();
    let ended = timeout(SOON, door.client.read(&mut [0; 1])).await.expect("the connection outlived its circuit");
    assert!(matches!(ended, Ok(0) | Err(_)), "{ended:?}");
    assert!(timeout(SOON, door.serving).await.unwrap().unwrap().is_ok());
}

#[tokio::test]
async fn a_request_without_an_end_is_not_kept() {
    let long = format!("X-Long: {}\r\n", "a".repeat(LONGEST_HEAD));
    let many = "X: y\r\n".repeat(MOST_HEADERS);
    for more in [long, many] {
        let mut door = door(true);
        // The door may close before it has taken everything.
        let _ = door.client.write_all(connect("verify.proton.me:443", &more).as_bytes()).await;
        let head = head(&mut door.client).await;
        assert!(head.is_empty() || status(&head) == Some("431"), "{head}");
        assert!(timeout(SOON, door.serving).await.expect("the door still listens").unwrap().is_err());
    }
}

#[tokio::test]
async fn nonsense_is_turned_away() {
    for junk in [&b"\x05\x01\x00"[..], b"\x16\x03\x01\x02\x00\x01\x00\x01", b"CONNECT\r\n\r\n", b"\xff\xfe\r\n\r\n"] {
        let mut door = door(true);
        door.client.write_all(junk).await.unwrap();
        door.client.shutdown().await.unwrap();
        let head = head(&mut door.client).await;
        assert!(head.is_empty() || status(&head) == Some("400"), "{junk:?}: {head}");
        assert!(door.asked.try_recv().is_err(), "{junk:?}");
    }
}

/// A client that says nothing, or stops in the middle, or waits after a refusal, loses its place at the door.
#[tokio::test(start_paused = true)]
async fn a_client_that_waits_is_let_go() {
    for opening in [String::new(), "CONNECT verify".to_string(), connect("verify.proton.me:443", "")] {
        let mut door = door(true);
        door.client.write_all(opening.as_bytes()).await.unwrap();
        let began = Instant::now();
        let ended = timeout(HANDSHAKE * 2, door.serving).await;
        assert!(ended.is_ok(), "{opening:?} kept the door");
        assert!(began.elapsed() >= HANDSHAKE - Duration::from_secs(1), "{opening:?}: after {:?}", began.elapsed());
    }
}
