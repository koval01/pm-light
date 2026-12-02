use super::{
    server::{CLOUDFLARE, GOOGLE, OPENDNS},
    *,
};
use hickory_proto::rr::rdata::{A, CNAME, MX, TXT};

fn answer(data: RData, ttl: u32) -> Record {
    Record::from_rdata(Name::from_ascii("example.com.").unwrap(), ttl, data)
}

fn reply(code: ResponseCode, records: Vec<Record>) -> Vec<u8> {
    let mut message = Message::response(0, OpCode::Query);
    message.metadata.response_code = code;
    message.add_answers(records);
    message.to_vec().unwrap()
}

#[test]
fn the_journal_names_only_protons_hosts() {
    assert!(is_protons("mail-api.proton.me") && is_protons("proton.me.") && is_protons("x.protonmail.ch"));
    assert!(!is_protons("proton.me.evil.example") && !is_protons("notproton.me") && !is_protons("gmail.com"));
    let mx = answer(RData::MX(MX::new(10, Name::from_ascii("mx.corp.example.").unwrap())), 60);
    let address = answer(RData::A(A::new(185, 70, 42, 36)), 300);
    let private = summary(&[mx, address.clone(), address.clone()], false);
    assert_eq!(private, "1 MX, 2 A");
    assert!(!private.contains("corp"));
    assert_eq!(summary(&[address], true), "A 185.70.42.36 (ttl 300 s)");
    assert_eq!(summary(&[], true), "nothing");
}

#[test]
fn mail_needs_a_host_or_an_address() {
    let host = |name: &str| vec![(10, name.to_string())];
    assert!(takes_mail(&host("mail.example.org."), false));
    assert!(takes_mail(&[], true));
    assert!(!takes_mail(&[], false));
    assert!(!takes_mail(&host("."), true));
}

#[test]
fn a_query_is_a_real_dns_message() {
    let bytes = encode_query("mail-api.proton.me", RecordType::A).unwrap();
    let message = Message::from_vec(&bytes).unwrap();
    assert!(message.metadata.recursion_desired);
    assert_eq!(message.queries[0].name().to_ascii().trim_end_matches('.'), "mail-api.proton.me");
}

#[test]
fn a_broken_name_is_refused_before_asking() {
    assert!(encode_query(&"a".repeat(300), RecordType::A).is_err());
}

#[test]
fn answers_are_read_by_kind() {
    let records = vec![
        answer(RData::A(A::new(1, 2, 3, 4)), 60),
        answer(RData::TXT(TXT::new(vec!["v=spf1 ".into(), "~all".into()])), 60),
        answer(RData::MX(MX::new(10, Name::from_ascii("mail.protonmail.ch.").unwrap())), 60),
        answer(RData::CNAME(CNAME(Name::from_ascii("a.example.").unwrap())), 60),
    ];
    let read = decode_answer(&reply(ResponseCode::NoError, records)).unwrap();
    assert_eq!(addresses(&read), ["1.2.3.4".parse::<IpAddr>().unwrap()]);
    assert_eq!(texts(&read), ["v=spf1 ~all"]);
    assert_eq!(mail_hosts(&read), [(10, "mail.protonmail.ch.".to_string())]);
    assert_eq!(aliases(&read), ["a.example."]);
}

#[test]
fn a_missing_name_is_an_empty_answer_and_a_failure_is_not() {
    assert!(decode_answer(&reply(ResponseCode::NXDomain, vec![])).unwrap().is_empty());
    assert!(matches!(decode_answer(&reply(ResponseCode::ServFail, vec![])), Err(Error::Network(_))));
    assert!(matches!(decode_answer(&reply(ResponseCode::Refused, vec![])), Err(Error::Network(_))));
}

#[test]
fn junk_cannot_panic_the_reader() {
    for junk in [&[][..], &[0xff; 12], &[0; 2048], b"<html>"] {
        let _ = decode_answer(junk);
    }
}

/// Someone on the network answers for a service with a certificate none of its authorities signed.
#[tokio::test(flavor = "multi_thread")]
async fn a_false_service_gets_no_query() {
    for service in [&QUAD9, &CLOUDFLARE, &GOOGLE, &OPENDNS] {
        let (address, reached) = crate::test_server::false_server(service.host);
        let road = Dns::to_service(service, &[address]).unwrap();
        let dns = Dns { road, label: service.name, cache: Arc::default() };
        assert!(matches!(dns.txt("example.com").await, Err(Error::Untrusted)), "{}", service.name);
        assert!(!reached.load(std::sync::atomic::Ordering::Relaxed), "a query reached the false server");
    }
}

#[test]
fn nothing_is_cached_for_too_short_or_too_long() {
    let record = |ttl| answer(RData::A(A::new(1, 1, 1, 1)), ttl);
    assert_eq!(seconds_to_keep(&[record(1)]), MIN_CACHE_SECONDS);
    assert_eq!(seconds_to_keep(&[record(86_400)]), MAX_CACHE_SECONDS);
    assert_eq!(seconds_to_keep(&[record(120), record(90)]), 90);
}

/// Reaches Quad9 and Proton, so it is not part of the sandboxed run.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "reaches the public DNS services"]
async fn live_every_service_resolves_through_doh() {
    for service in [&QUAD9, &CLOUDFLARE, &GOOGLE, &OPENDNS] {
        let dns = Dns::new(&Server::Public(service)).unwrap();
        let found = Dns::addresses_of(dns.road.clone(), dns.label, dns.cache.clone(), "mail-api.proton.me".into());
        assert!(!found.await.unwrap().is_empty(), "{}", service.name);
        assert!(dns.txt("proton.me").await.unwrap().iter().any(|text| text.starts_with("v=spf1")), "{}", service.name);
        // Every address built in, and not only the one that happened to answer.
        for address in service.addresses().into_iter().filter(SocketAddr::is_ipv4) {
            let road = Dns::to_service(service, &[address]).unwrap();
            Dns { road, label: service.name, cache: Arc::default() }.ping().await.unwrap();
        }
    }
}

/// A person's own server, encrypted and not, and the system's: the same name, and an address each.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "reaches Quad9 and the system's resolver"]
async fn live_other_servers_answer_too() {
    for own in ["https://9.9.9.9/dns-query", "https://dns.quad9.net", "9.9.9.9"] {
        let dns = Dns::new(&Server::of("own", own).unwrap()).unwrap();
        dns.ping().await.unwrap();
        assert!(!dns.mx("proton.me").await.unwrap().is_empty(), "{own}");
    }
    Dns::new(&Server::System).unwrap().ping().await.unwrap();
}

/// A redirect would take the question to a server nobody chose.
#[tokio::test(flavor = "multi_thread")]
async fn a_redirect_is_not_followed() {
    use std::io::{Read, Write};
    let second = crate::test_server::serve(|_, _| Some((200, "")));
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let location = second.base.clone();
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let _ = stream.read(&mut [0; 4096]);
            let _ = write!(stream, "HTTP/1.1 307 X\r\nLocation: {location}/x\r\nContent-Length: 0\r\n\r\n");
        }
    });
    let http = https_client(QUAD9.tls().unwrap()).https_only(false).build().unwrap();
    assert!(over_https(&http, &base, "example.com", RecordType::A).await.is_err());
    assert!(second.seen.lock().is_empty(), "the question followed a redirect");
}

/// Through Tor a look at the server would go around it.
#[test]
fn nothing_is_looked_at_through_tor() {
    let source = include_str!("../dns.rs");
    let through = source.split("pub fn through(").nth(1).unwrap().split("\n    }\n").next().unwrap();
    assert!(through.contains("looked_at: None"));
}

#[tokio::test]
async fn the_system_is_asked_for_addresses_alone() {
    let dns = Dns::new(&Server::System).unwrap();
    assert!(!dns.ask("localhost", RecordType::A).await.unwrap().is_empty());
    for kind in [RecordType::MX, RecordType::TXT, RecordType::CNAME] {
        assert!(matches!(dns.ask("localhost", kind).await, Err(Error::Network(_))), "{kind}");
    }
    assert!(dns.accepts_mail("localhost").await.is_err(), "a lookup not made was taken for an answer");
}

/// A real, valid site under another authority stands in for a false Quad9 with a real certificate.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "reaches Proton"]
async fn live_the_quad9_connection_refuses_other_authorities() {
    let http = reqwest::Client::builder().use_preconfigured_tls(QUAD9.tls().unwrap()).no_proxy().build().unwrap();
    let refused = http.get("https://letsencrypt.org/").send().await.unwrap_err();
    assert!(matches!(Error::from(refused), Error::Untrusted));
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "reaches Quad9"]
async fn live_quad9_is_refused_when_its_chain_is_not_trusted() {
    let mut roots = rustls::RootCertStore::empty();
    roots.extend(
        webpki_roots::TLS_SERVER_ROOTS
            .iter()
            .filter(|r| !String::from_utf8_lossy(r.subject.as_ref()).contains("DigiCert"))
            .cloned(),
    );
    let config = rustls::ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_root_certificates(roots)
        .with_no_client_auth();
    let http = reqwest::Client::builder()
        .use_preconfigured_tls(config)
        .resolve_to_addrs(QUAD9.host, &QUAD9.addresses())
        .build()
        .unwrap();
    let refused = http.post(QUAD9.endpoint()).send().await.unwrap_err();
    assert!(matches!(Error::from(refused), Error::Untrusted));
}

#[tokio::test(flavor = "multi_thread")]
async fn an_endless_answer_is_not_kept_in_memory() {
    let server = crate::test_server::serve(|_, _| Some((200, "a".repeat(LONGEST_ANSWER + 1))));
    let http = reqwest::Client::builder().no_proxy().build().unwrap();
    let refused = over_https(&http, &server.base, "example.com", RecordType::A).await;
    assert!(matches!(refused, Err(Error::Other(text)) if text.contains("too long")));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_that_refuses_is_silence_and_not_an_answer() {
    let server = crate::test_server::serve(|_, _| Some((403, "")));
    let http = reqwest::Client::builder().no_proxy().build().unwrap();
    let refused = over_https(&http, &server.base, "example.com", RecordType::A).await;
    assert!(matches!(refused, Err(Error::Network(_))));
}

/// A plain DNS server on this machine. It answers each kind of question as `answer` says, and counts the questions.
async fn fake(
    answer: impl Fn(RecordType) -> (ResponseCode, Vec<RData>) + Send + 'static,
) -> (Dns, Arc<Mutex<Vec<RecordType>>>) {
    let socket = tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let address = socket.local_addr().unwrap();
    let asked = Arc::new(Mutex::new(Vec::new()));
    let seen = asked.clone();
    tokio::spawn(async move {
        let mut room = vec![0; 4096];
        while let Ok((length, from)) = socket.recv_from(&mut room).await {
            let question = Message::from_vec(&room[..length]).unwrap();
            let query = question.queries[0].clone();
            seen.lock().push(query.query_type());
            let (code, data) = answer(query.query_type());
            let mut message = Message::response(question.metadata.id, OpCode::Query);
            message.metadata.response_code = code;
            message.add_query(query.clone());
            message.add_answers(data.into_iter().map(|data| Record::from_rdata(query.name().clone(), 60, data)));
            socket.send_to(&message.to_vec().unwrap(), from).await.unwrap();
        }
    });
    (Dns::new(&Server::Own(Own::Plain(address))).unwrap(), asked)
}

fn v4() -> RData {
    RData::A(A::new(192, 0, 2, 1))
}

fn v6() -> RData {
    RData::AAAA(hickory_proto::rr::rdata::AAAA::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 1))
}

fn mail_host(host: &str) -> RData {
    RData::MX(MX::new(10, Name::from_ascii(host).unwrap()))
}

#[tokio::test]
async fn both_kinds_of_address_are_found() {
    let (dns, _) = fake(|kind| match kind {
        RecordType::A => (ResponseCode::NoError, vec![v4()]),
        RecordType::AAAA => (ResponseCode::NoError, vec![v6()]),
        _ => (ResponseCode::NoError, vec![]),
    })
    .await;
    let mut found = dns.addresses("example.com").await.unwrap();
    found.sort();
    assert_eq!(found, ["192.0.2.1".parse::<IpAddr>().unwrap(), "2001:db8::1".parse().unwrap()]);
}

#[tokio::test]
async fn an_answer_is_kept_for_its_time_and_not_asked_again() {
    let (dns, asked) = fake(|_| (ResponseCode::NoError, vec![v4()])).await;
    let first = dns.addresses("example.com").await.unwrap();
    let questions = asked.lock().len();
    assert_eq!(dns.addresses("example.com").await.unwrap(), first);
    assert_eq!(asked.lock().len(), questions, "a kept answer was asked for again");
    dns.addresses("example.org").await.unwrap();
    assert!(asked.lock().len() > questions, "another name was answered from what was kept");
}

#[tokio::test]
async fn a_failure_of_one_kind_of_address_leaves_the_other() {
    let (dns, _) = fake(|kind| match kind {
        RecordType::A => (ResponseCode::NoError, vec![v4()]),
        _ => (ResponseCode::ServFail, vec![]),
    })
    .await;
    assert_eq!(dns.addresses("example.com").await.unwrap(), ["192.0.2.1".parse::<IpAddr>().unwrap()]);
    let (failing, _) = fake(|_| (ResponseCode::ServFail, vec![])).await;
    assert!(failing.addresses("example.com").await.is_err());
}

#[tokio::test]
async fn a_ping_is_a_real_question_and_fails_with_it() {
    let (dns, asked) = fake(|_| (ResponseCode::ServFail, vec![])).await;
    assert!(dns.ping().await.is_err());
    assert_eq!(*asked.lock(), [RecordType::A]);
    let (answering, _) = fake(|_| (ResponseCode::NoError, vec![v4()])).await;
    answering.ping().await.unwrap();
}

#[tokio::test]
async fn a_domain_with_mail_hosts_takes_mail_and_its_address_is_not_asked() {
    let (dns, asked) = fake(|kind| match kind {
        RecordType::MX => (ResponseCode::NoError, vec![mail_host("mx.example.com.")]),
        _ => (ResponseCode::ServFail, vec![]),
    })
    .await;
    assert!(dns.accepts_mail("example.com").await.unwrap());
    assert_eq!(*asked.lock(), [RecordType::MX]);
}

#[tokio::test]
async fn a_domain_without_mail_hosts_takes_mail_only_at_an_address() {
    let (with_address, _) = fake(|kind| match kind {
        RecordType::A => (ResponseCode::NoError, vec![v4()]),
        _ => (ResponseCode::NoError, vec![]),
    })
    .await;
    assert!(with_address.accepts_mail("example.com").await.unwrap());
    let (nothing, _) = fake(|_| (ResponseCode::NXDomain, vec![])).await;
    assert!(!nothing.accepts_mail("example.com").await.unwrap());
    let (refusing, _) = fake(|kind| match kind {
        RecordType::MX => (ResponseCode::NoError, vec![mail_host(".")]),
        _ => (ResponseCode::NoError, vec![v4()]),
    })
    .await;
    assert!(!refusing.accepts_mail("example.com").await.unwrap(), "an MX of . says no mail");
}

#[tokio::test]
async fn an_alias_is_read() {
    let (dns, _) = fake(|kind| match kind {
        RecordType::CNAME => {
            (ResponseCode::NoError, vec![RData::CNAME(CNAME(Name::from_ascii("real.example.").unwrap()))])
        }
        _ => (ResponseCode::NoError, vec![]),
    })
    .await;
    let aliases = dns.cname("www.example.com").await.unwrap();
    assert_eq!(aliases.len(), 1);
    assert!(aliases[0].starts_with("real.example"), "{aliases:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_answer_at_the_length_limit_is_read_and_a_short_one_too() {
    for length in [12, LONGEST_ANSWER] {
        let server = crate::test_server::serve(move |_, _| Some((200, "a".repeat(length))));
        let http = reqwest::Client::builder().no_proxy().build().unwrap();
        let read = over_https(&http, &server.base, "example.com", RecordType::A).await;
        assert!(matches!(&read, Err(Error::Other(text)) if text.contains("broken")), "{length}: {read:?}");
    }
}

#[test]
fn the_system_s_addresses_are_sorted_by_kind() {
    let found: Vec<IpAddr> = vec!["192.0.2.1".parse().unwrap(), "2001:db8::1".parse().unwrap()];
    let v4_only: Vec<RData> = of_kind(found.clone(), RecordType::A).collect();
    let v6_only: Vec<RData> = of_kind(found.clone(), RecordType::AAAA).collect();
    assert_eq!(v4_only, [v4()]);
    assert_eq!(v6_only, [v6()]);
    assert_eq!(of_kind(found, RecordType::MX).count(), 0);
}

#[test]
fn through_tor_a_question_has_its_usual_time_after_the_circuit() {
    assert_eq!(THROUGH_TOR, crate::tor::CONNECT_TIMEOUT + TIMEOUT);
}

#[test]
fn a_block_page_is_told_from_a_broken_answer() {
    assert!(looks_like_text(b"<html>blocked</html>") && looks_like_text(br#"{"error":1}"#));
    assert!(!looks_like_text(b"\0\0\x81\x80") && !looks_like_text(b""));
}

#[test]
fn an_answer_is_kept_only_until_its_time_runs_out() {
    let now = Instant::now();
    assert!(still_kept(now + Duration::from_secs(60)));
    let past = now.checked_sub(Duration::from_secs(1)).unwrap();
    assert!(!still_kept(past));
}
