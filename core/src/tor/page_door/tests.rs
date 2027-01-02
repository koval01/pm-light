use super::*;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    time::{Duration, timeout},
};

/// Well under the door's own limit for a client that does not finish asking, which ends a connection too.
const SOON: Duration = Duration::from_secs(3);

/// A page that goes takes its door along, and with it the connections that came in by it. Before, they went on.
#[tokio::test(flavor = "multi_thread")]
async fn a_dropped_door_ends_its_connections_and_lets_no_more_in() {
    let door = PageDoor::open(Weak::new()).unwrap();
    let address = door.address();
    assert!(address.ip().is_loopback());
    let mut stream = TcpStream::connect(address).await.unwrap();
    stream.write_all(&[5, 1, 0]).await.unwrap();
    let mut greeting = [0_u8; 2];
    timeout(SOON, stream.read_exact(&mut greeting)).await.unwrap().unwrap();
    assert_eq!(greeting, [5, 0], "the door did not let the page in");
    drop(door);
    let mut rest = [0_u8; 1];
    let ended = timeout(SOON, stream.read(&mut rest)).await.expect("the connection outlived its door");
    assert!(matches!(ended, Ok(0) | Err(_)), "{ended:?}");
    assert!(TcpStream::connect(address).await.is_err(), "the door is still open");
}
