use super::*;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    time::{Duration, timeout},
};

/// Well under the door's own limit for a client that does not finish asking, which ends a connection too.
const SOON: Duration = Duration::from_secs(3);

/// The status the door answers a request for Proton's page with.
async fn said(stream: &mut TcpStream, credentials: &str) -> String {
    let asking = format!(
        "CONNECT verify.proton.me:443 HTTP/1.1\r\nHost: verify.proton.me:443\r\nProxy-Authorization: Basic {credentials}\r\n\r\n"
    );
    stream.write_all(asking.as_bytes()).await.unwrap();
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        head.push(timeout(SOON, stream.read_u8()).await.expect("no answer").expect("closed"));
    }
    String::from_utf8(head).unwrap().split(' ').nth(1).unwrap().to_string()
}

/// A page that goes takes its door along, and with it the connections that came in by it. Before, they went on.
#[tokio::test(flavor = "multi_thread")]
async fn a_dropped_door_ends_its_connections_and_lets_no_more_in() {
    let door = PageDoor::open(Weak::new()).unwrap();
    let way = door.way();
    assert!(way.address.ip().is_loopback());
    let mut stream = TcpStream::connect(way.address).await.unwrap();
    let credentials = connect::credentials(&way.name, &way.password);
    assert_eq!(said(&mut stream, &credentials).await, "502", "let in, and there is no Tor behind the door");
    drop(door);
    let mut rest = [0_u8; 1];
    let ended = timeout(SOON, stream.read(&mut rest)).await.expect("the connection outlived its door");
    assert!(matches!(ended, Ok(0) | Err(_)), "{ended:?}");
    assert!(TcpStream::connect(way.address).await.is_err(), "the door is still open");
}

/// Another program does not know the password, and that of an earlier page is worth nothing.
#[tokio::test(flavor = "multi_thread")]
async fn each_door_has_a_password_of_its_own() {
    let (first, second) = (PageDoor::open(Weak::new()).unwrap(), PageDoor::open(Weak::new()).unwrap());
    let (first, second) = (first.way(), second.way());
    assert!(first.name != second.name && first.password != second.password);
    assert!([&first, &second].iter().all(|way| way.name.len() == 32 && way.password.len() == 32));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_password_of_another_door_opens_nothing() {
    let (one, other) = (PageDoor::open(Weak::new()).unwrap(), PageDoor::open(Weak::new()).unwrap());
    let mut stream = TcpStream::connect(one.way().address).await.unwrap();
    for credentials in [String::new(), connect::credentials(&other.way().name, &other.way().password)] {
        assert_eq!(said(&mut stream, &credentials).await, "407");
    }
}
