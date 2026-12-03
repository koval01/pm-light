use super::*;
use hickory_proto::rr::{RData, Record, rdata::A};
use std::str::FromStr as _;
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};
use tokio::net::TcpListener;

const NAME: &str = "mail-api.proton.me";

fn reply(asked: &Message) -> Message {
    let mut message = Message::response(asked.metadata.id, OpCode::Query);
    for query in &asked.queries {
        message.add_query(query.clone());
    }
    let owner = Name::from_ascii("mail-api.proton.me.").unwrap();
    message.add_answers([Record::from_rdata(owner, 60, RData::A(A::new(185, 70, 42, 36)))]);
    message
}

/// A server on this machine, which answers each datagram with what `answer` makes of it.
async fn server(answer: impl Fn(&Message, usize) -> Vec<Vec<u8>> + Send + 'static) -> (SocketAddr, Arc<AtomicUsize>) {
    let socket = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let address = socket.local_addr().unwrap();
    let count = Arc::new(AtomicUsize::new(0));
    let seen = count.clone();
    tokio::spawn(async move {
        let mut room = vec![0; DATAGRAM];
        while let Ok((length, from)) = socket.recv_from(&mut room).await {
            let asked = Message::from_vec(&room[..length]).unwrap();
            for datagram in answer(&asked, seen.fetch_add(1, Ordering::Relaxed)) {
                socket.send_to(&datagram, from).await.unwrap();
            }
        }
    });
    (address, count)
}

#[tokio::test]
async fn a_true_answer_is_taken() {
    let (address, count) = server(|asked, _| vec![reply(asked).to_vec().unwrap()]).await;
    let bytes = ask(address, NAME, RecordType::A).await.unwrap();
    assert_eq!(Message::from_vec(&bytes).unwrap().answers.len(), 1);
    assert_eq!(count.load(Ordering::Relaxed), 1);
}

/// Made-up answers come first, as from someone racing the server: each is passed over, and the true one is taken.
#[tokio::test]
async fn an_answer_to_another_question_is_passed_over() {
    let (address, _) = server(|asked, _| {
        let mut other_id = reply(asked);
        other_id.metadata.id ^= 1;
        let mut not_a_response = reply(asked);
        not_a_response.metadata.message_type = MessageType::Query;
        let mut other_name = reply(asked);
        other_name.queries = vec![Query::query(Name::from_ascii("evil.example.").unwrap(), RecordType::A)];
        let mut other_kind = reply(asked);
        other_kind.queries = vec![Query::query(asked.queries[0].name().clone(), RecordType::MX)];
        let mut no_question = reply(asked);
        no_question.queries = Vec::new();
        let mut sent: Vec<Vec<u8>> = vec![Vec::new(), vec![0xff; 40]];
        for mut lie in [other_id, not_a_response, other_name, other_kind, no_question] {
            lie.answers.clear();
            sent.push(lie.to_vec().unwrap());
        }
        sent.push(reply(asked).to_vec().unwrap());
        sent
    })
    .await;
    let bytes = ask(address, NAME, RecordType::A).await.unwrap();
    assert_eq!(Message::from_vec(&bytes).unwrap().answers.len(), 1);
}

/// Takes as long as giving up does.
#[tokio::test]
async fn silence_is_asked_again_and_then_given_up() {
    let (address, count) = server(|_, _| Vec::new()).await;
    assert!(matches!(ask(address, NAME, RecordType::A).await, Err(Error::Network(_))));
    assert_eq!(count.load(Ordering::Relaxed), TRIES);
}

#[tokio::test]
async fn a_lost_datagram_is_asked_for_again() {
    let (address, count) =
        server(|asked, nth| if nth == 0 { Vec::new() } else { vec![reply(asked).to_vec().unwrap()] }).await;
    assert!(ask(address, NAME, RecordType::A).await.is_ok());
    assert_eq!(count.load(Ordering::Relaxed), 2);
}

/// Both protocols on one port: cut short over UDP, whole over TCP.
async fn cut_short(over_tcp: impl Fn(&Message) -> Message + Send + 'static) -> SocketAddr {
    let (socket, listener) = loop {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        if let Ok(socket) = UdpSocket::bind(listener.local_addr().unwrap()).await {
            break (socket, listener);
        }
    };
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let mut room = vec![0; DATAGRAM];
        let (length, from) = socket.recv_from(&mut room).await.unwrap();
        let mut answer = reply(&Message::from_vec(&room[..length]).unwrap());
        answer.answers.clear();
        answer.metadata.truncation = true;
        socket.send_to(&answer.to_vec().unwrap(), from).await.unwrap();
        let (mut stream, _) = listener.accept().await.unwrap();
        let length = stream.read_u16().await.unwrap();
        let mut asked = vec![0; usize::from(length)];
        stream.read_exact(&mut asked).await.unwrap();
        let whole = over_tcp(&Message::from_vec(&asked).unwrap()).to_vec().unwrap();
        stream.write_u16(u16::try_from(whole.len()).unwrap()).await.unwrap();
        stream.write_all(&whole).await.unwrap();
    });
    address
}

#[tokio::test]
async fn an_answer_cut_short_is_asked_for_over_tcp() {
    let address = cut_short(reply).await;
    let bytes = ask(address, NAME, RecordType::A).await.unwrap();
    assert_eq!(Message::from_vec(&bytes).unwrap().answers.len(), 1);
}

#[tokio::test]
async fn another_s_answer_over_tcp_is_refused() {
    let address = cut_short(|asked| {
        let mut lie = reply(asked);
        lie.metadata.id ^= 1;
        lie
    })
    .await;
    assert!(ask(address, NAME, RecordType::A).await.is_err());
}

#[test]
fn questions_are_numbered_at_random() {
    let ids: std::collections::HashSet<u16> =
        (0..64).map(|_| question(NAME, RecordType::A).unwrap().0.metadata.id).collect();
    assert!(ids.len() > 32, "{}", ids.len());
}

#[test]
fn a_broken_name_is_refused_before_asking() {
    assert!(question(&"a".repeat(300), RecordType::A).is_err());
}

/// `localhost` is known to every system without asking anyone.
#[tokio::test]
async fn the_system_answers_with_addresses() {
    assert!(system("localhost").await.unwrap().iter().all(IpAddr::is_loopback));
}

/// A server that is not there answers each datagram with a refusal from the system: each try ends at once, and after
/// the last the lookup fails instead of waiting or going elsewhere.
#[tokio::test]
async fn a_closed_port_is_tried_again_and_then_given_up() {
    let socket = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    let address = socket.local_addr().unwrap();
    drop(socket);
    let started = std::time::Instant::now();
    assert!(matches!(ask(address, NAME, RecordType::A).await, Err(Error::Network(_))));
    assert!(started.elapsed() < PATIENCE, "a refusal was waited out as silence");
}

/// UDP says the answer is long, and nothing listens on TCP: a failure, not the cut answer taken as whole.
#[tokio::test]
async fn a_cut_answer_with_nobody_on_tcp_is_a_failure() {
    let (address, _) = server(|asked, _| {
        let mut answer = reply(asked);
        answer.answers.clear();
        answer.metadata.truncation = true;
        vec![answer.to_vec().unwrap()]
    })
    .await;
    assert!(ask(address, NAME, RecordType::A).await.is_err());
}

/// A TCP server that takes the question and never answers is given its time and no more.
#[tokio::test]
async fn silence_over_tcp_ends_in_time() {
    let (socket, listener) = loop {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        if let Ok(socket) = UdpSocket::bind(listener.local_addr().unwrap()).await {
            break (socket, listener);
        }
    };
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let mut room = vec![0; DATAGRAM];
        let (length, from) = socket.recv_from(&mut room).await.unwrap();
        let mut answer = reply(&Message::from_vec(&room[..length]).unwrap());
        answer.metadata.truncation = true;
        socket.send_to(&answer.to_vec().unwrap(), from).await.unwrap();
        let (_held, _) = listener.accept().await.unwrap();
        tokio::time::sleep(PATIENCE * 4).await;
    });
    let started = std::time::Instant::now();
    assert!(matches!(ask(address, NAME, RecordType::A).await, Err(Error::Network(_))));
    assert!(started.elapsed() < PATIENCE * 2, "{:?}", started.elapsed());
}

/// A TCP answer that says it is longer than what comes is a failure, not a hang and not a short answer.
#[tokio::test]
async fn a_tcp_answer_shorter_than_it_says_is_refused() {
    let (socket, listener) = loop {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        if let Ok(socket) = UdpSocket::bind(listener.local_addr().unwrap()).await {
            break (socket, listener);
        }
    };
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let mut room = vec![0; DATAGRAM];
        let (length, from) = socket.recv_from(&mut room).await.unwrap();
        let asked = Message::from_vec(&room[..length]).unwrap();
        let mut answer = reply(&asked);
        answer.metadata.truncation = true;
        socket.send_to(&answer.to_vec().unwrap(), from).await.unwrap();
        let (mut stream, _) = listener.accept().await.unwrap();
        let mut question = vec![0; usize::from(stream.read_u16().await.unwrap())];
        stream.read_exact(&mut question).await.unwrap();
        let whole = reply(&asked).to_vec().unwrap();
        stream.write_u16(u16::try_from(whole.len() + 100).unwrap()).await.unwrap();
        stream.write_all(&whole).await.unwrap();
    });
    assert!(ask(address, NAME, RecordType::A).await.is_err());
}

/// A name the system cannot take fails at once, with no answer made up for it.
#[tokio::test]
async fn the_system_refuses_what_is_no_name() {
    assert!(matches!(system("no\0name").await, Err(Error::Network(_))));
}

/// The system's resolver as a connection uses it, to find a server of the person's own by its name.
#[tokio::test]
async fn the_system_finds_a_server_by_name_for_a_connection() {
    let found: Vec<SocketAddr> = SystemNames.resolve(HostName::from_str("localhost").unwrap()).await.unwrap().collect();
    assert!(!found.is_empty() && found.iter().all(|place| place.ip().is_loopback() && place.port() == 0), "{found:?}");
}
