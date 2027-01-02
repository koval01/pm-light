//! A real socket for tests of what Proton answers, so requests pass through the real HTTP client.

use parking_lot::Mutex;
use std::{
    io::{Read, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

pub struct Server {
    pub base: String,
    /// The paths asked for, in order.
    pub seen: Arc<Mutex<Vec<String>>>,
}

impl Server {
    /// Waits until this many requests have come. A test whose request never comes fails here and does not hang.
    pub async fn asked(&self, times: usize) {
        for _ in 0..2000 {
            if self.seen.lock().len() >= times {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
        panic!("{} requests came, not {times}", self.seen.lock().len());
    }
}

/// A request as it came, the body in bytes: an upload is not text.
pub struct Request {
    pub method: String,
    pub path: String,
    pub head: String,
    pub body: Vec<u8>,
}

impl Request {
    pub fn json(&self) -> serde_json::Value {
        serde_json::from_slice(&self.body).unwrap_or_default()
    }

    /// The parts of a form by name, each as its bytes.
    pub fn form(&self) -> std::collections::BTreeMap<String, Vec<u8>> {
        let boundary = self.head.split("boundary=").nth(1).and_then(|rest| rest.split_whitespace().next()).unwrap();
        let mark = format!("--{boundary}").into_bytes();
        let starts: Vec<usize> =
            (0..self.body.len()).filter(|at| self.body.get(*at..).unwrap().starts_with(&mark)).collect();
        let mut parts = std::collections::BTreeMap::new();
        for pair in starts.windows(2) {
            let part = &self.body[pair[0] + mark.len() + 2..pair[1] - 2];
            let split = (0..part.len()).find(|at| part[*at..].starts_with(b"\r\n\r\n")).unwrap();
            let head = String::from_utf8(part[..split].to_vec()).unwrap();
            let name = head.split("name=\"").nth(1).and_then(|rest| rest.split('"').next()).unwrap();
            parts.insert(name.to_string(), part[split + 4..].to_vec());
        }
        parts
    }
}

fn read_whole(stream: &mut TcpStream) -> Request {
    let (mut request, mut chunk) = (Vec::new(), [0; 4096]);
    let mut split = None;
    while let Ok(read) = stream.read(&mut chunk) {
        request.extend_from_slice(chunk.get(..read).unwrap_or_default());
        split = split.or_else(|| request.windows(4).position(|four| four == b"\r\n\r\n"));
        if read == 0 {
            break;
        }
        let Some(split) = split else { continue };
        let head = String::from_utf8_lossy(&request[..split]);
        let length = head.lines().find_map(|line| {
            let (name, value) = line.split_once(':')?;
            name.eq_ignore_ascii_case("content-length").then(|| value.trim().parse::<usize>().ok())?
        });
        if request.len() - split - 4 >= length.unwrap_or(0) {
            break;
        }
    }
    let split = split.unwrap_or(request.len());
    let head = String::from_utf8_lossy(&request[..split]).to_string();
    let mut words = head.split_whitespace().map(str::to_string);
    Request {
        method: words.next().unwrap_or_default(),
        path: words.next().unwrap_or_default(),
        body: request.get(split + 4..).unwrap_or_default().to_vec(),
        head,
    }
}

fn read_request(stream: &mut TcpStream) -> String {
    read_whole(stream).path
}

/// `answer` gets the path and how many requests came before, and gives a status and a body, written in the code or
/// made for the request. `None` closes the server, and from then on nothing answers, as when a network drops.
pub fn serve<B: AsRef<str>>(answer: impl Fn(&str, usize) -> Option<(u16, B)> + Send + 'static) -> Server {
    serve_whole(move |request, index| answer(&request.path, index))
}

/// The same for a test that has to see what was sent, and not only where.
pub fn serve_whole<B: AsRef<str>>(answer: impl Fn(&Request, usize) -> Option<(u16, B)> + Send + 'static) -> Server {
    serve_asking("0", answer)
}

/// The same, with every answer asking to come back in `wait` seconds.
pub fn serve_asking<B: AsRef<str>>(
    wait: &'static str,
    answer: impl Fn(&Request, usize) -> Option<(u16, B)> + Send + 'static,
) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = seen.clone();
    std::thread::spawn(move || {
        for (index, stream) in listener.incoming().enumerate() {
            let mut stream = stream.unwrap();
            let request = read_whole(&mut stream);
            log.lock().push(request.path.clone());
            let Some((status, body)) = answer(&request, index) else { return };
            let body = body.as_ref();
            let length = body.len();
            let reply = format!(
                "HTTP/1.1 {status} X\r\nRetry-After: {wait}\r\nConnection: close\r\n\
                 Content-Length: {length}\r\n\r\n{body}"
            );
            let _ = stream.write_all(reply.as_bytes());
        }
    });
    Server { base, seen }
}

/// A client for a server on this machine. It trusts no one over TLS, and has to be told so: no cryptography is assumed.
pub fn plain_client() -> reqwest::ClientBuilder {
    reqwest::Client::builder().no_proxy().use_preconfigured_tls(crate::tls::pinned_config(&[]).unwrap())
}

/// A server anyone could set up on the network: valid TLS, for the right name, from no one trusted.
/// The flag is raised if it ever gets to read a request.
pub fn false_server(name: &str) -> (SocketAddr, Arc<AtomicBool>) {
    let key = rcgen::KeyPair::generate().unwrap();
    let certificate = rcgen::CertificateParams::new(vec![name.to_string()]).unwrap().self_signed(&key).unwrap();
    let private = rustls::pki_types::PrivateKeyDer::try_from(key.serialize_der()).unwrap();
    let provider = crate::tls::provider();
    let config = rustls::ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![certificate.der().clone()], private)
        .unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let reached = Arc::new(AtomicBool::new(false));
    let flag = reached.clone();
    let config = Arc::new(config);
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut stream = stream;
            let Ok(mut session) = rustls::ServerConnection::new(config.clone()) else { continue };
            let mut tls = rustls::Stream::new(&mut session, &mut stream);
            if matches!(tls.read(&mut [0; 16]), Ok(read) if read > 0) {
                flag.store(true, Ordering::Relaxed);
            }
        }
    });
    (address, reached)
}

/// Answers in the order given, and then stops answering.
pub fn script(replies: &[(u16, &'static str)]) -> Server {
    let replies = replies.to_vec();
    serve(move |_, index| replies.get(index).copied())
}

/// A server that sends every request on to `/elsewhere` of `then`, which records whether anyone followed.
pub fn redirecting(then: &Server) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let seen = Arc::new(Mutex::new(Vec::new()));
    let (log, location) = (seen.clone(), format!("{}/elsewhere", then.base));
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            log.lock().push(read_request(&mut stream));
            let _ = write!(
                stream,
                "HTTP/1.1 307 X\r\nLocation: {location}\r\nConnection: close\r\nContent-Length: 0\r\n\r\n"
            );
        }
    });
    Server { base, seen }
}

/// A server that answers every request with `body` and does not say how long it is: the client learns only by reading
/// to the end, as with an answer sent in chunks.
pub fn unmeasured(body: String) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = seen.clone();
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            log.lock().push(read_request(&mut stream));
            let _ = write!(stream, "HTTP/1.1 200 X\r\nConnection: close\r\n\r\n{body}");
        }
    });
    Server { base, seen }
}
