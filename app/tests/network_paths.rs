//! Every way out to the network is named here, with the one file each may live in. A person who chose Tor must not
//! be exposed by a new connection added somewhere nobody thought to route through it: such a line fails this test
//! until it is checked and listed, with what keeps it inside Tor written beside it.

#![allow(clippy::expect_used, clippy::indexing_slicing, reason = "a test that cannot read its files must fail")]

use std::{
    fs,
    path::{Path, PathBuf},
};

/// What can reach the network or the outside world, and the only files that may use it.
const WAYS_OUT: &[(&str, &[&str], &str)] = &[
    (
        "reqwest::Client::builder",
        &["core/src/client/connection.rs", "core/src/dns.rs"],
        "Proton's API and the DNS server: through Tor when it is chosen",
    ),
    ("reqwest::get", &[], "a request with no chosen way"),
    ("reqwest::blocking", &[], "a request with no chosen way"),
    (
        "TcpStream::connect",
        &["core/src/dns/plain.rs", "core/src/probe.rs"],
        "a long answer of the plain DNS server the person named, and a look at each step towards a server that did not \
         answer: only when the way is direct",
    ),
    (
        "TcpListener::bind",
        &["core/src/tor/socks.rs", "app/src/nowhere.rs"],
        "the door to Tor, and the door to nowhere that closes every connection of the app's pages: loopback only",
    ),
    (
        "UdpSocket",
        &["core/src/dns/plain.rs"],
        "the plain DNS server the person named: only when the way is direct, since Tor carries no UDP",
    ),
    ("ToSocketAddrs", &[], "the system's resolver"),
    (
        "lookup_host",
        &["core/src/dns/plain.rs"],
        "the system's resolver, when the person chose it and the way is direct",
    ),
    ("getaddrinfo", &[], "the system's resolver"),
    ("open::that", &["app/src/outside.rs"], "a link to the browser, which asks first under Tor"),
    (
        ".with_url(",
        &["app/src/mail_view.rs", "app/src/composer/editor.rs", "app/src/preview/engine.rs", "app/src/verify.rs"],
        "webviews: the app's own protocols, and Proton's page through Tor",
    ),
    (
        "load_url(",
        &["app/src/mail_view.rs", "app/src/composer/editor.rs", "app/src/verify.rs"],
        "the mail and the editor again over the app's own protocols, and Proton's page again in its own webview, \
         whose way through Tor stays",
    ),
    (
        "with_proxy_config",
        &["app/src/verify/webrtc.rs", "app/src/webviews.rs"],
        "Proton's page through Tor, and the app's own pages to the door to nowhere",
    ),
    (
        "impl NetProvider for",
        &["core/src/page/pictures.rs"],
        "what Blitz asks for while it lays out a mail: answered from the page itself, nothing fetched",
    ),
    ("blitz_net", &[], "Blitz's own HTTP client, which would fetch what a mail names"),
    ("blitz_shell", &[], "Blitz's window, which brings blitz_net"),
    ("hyper::Client", &[], "an HTTP client of its own"),
    ("ureq::", &[], "an HTTP client of its own"),
    (
        "Command::new",
        &["app/src/guard.rs", "app/src/protection.rs", "app/src/webviews/confined.rs"],
        "the app starting itself again, and a trial of the sandbox for pages",
    ),
];

fn files(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in fs::read_dir(folder).expect("a folder of the project").flatten() {
        let path = entry.path();
        if path.is_dir() {
            found.extend(files(&path));
        } else if path.extension().is_some_and(|end| end == "rs") {
            found.push(path);
        }
    }
    found
}

/// The code a program is built from: files of tests, and the tests at the end of a file, are left out.
fn shipped(path: &Path) -> Option<String> {
    let text = path.to_string_lossy();
    if text.contains("/tests/") || text.ends_with("tests.rs") || text.ends_with("test_server.rs") {
        return None;
    }
    let source = fs::read_to_string(path).expect("a source file");
    Some(without_test_modules(&source))
}

/// The source with each `#[cfg(test)] mod tests { ... }` taken out, braces counted, and everything around it kept:
/// code after a test module must be read as well.
fn without_test_modules(source: &str) -> String {
    let mut kept = String::new();
    let mut rest = source;
    while let Some(at) = rest.find("#[cfg(test)]\nmod tests") {
        kept.push_str(rest.get(..at).unwrap_or_default());
        let module = rest.get(at..).unwrap_or_default();
        let Some(open) = module.find(['{', ';']) else { break };
        if module.get(open..=open) == Some(";") {
            rest = module.get(open + 1..).unwrap_or_default();
            continue;
        }
        let mut depth = 0usize;
        let mut end = module.len();
        for (position, c) in module.char_indices().skip(open) {
            match c {
                '{' => depth += 1,
                '}' => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        end = position + 1;
                        break;
                    }
                }
                _ => {}
            }
        }
        rest = module.get(end..).unwrap_or_default();
    }
    kept.push_str(rest);
    kept
}

#[test]
fn every_way_out_is_where_it_is_known_to_be() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("the project");
    let mut sources = Vec::new();
    for folder in ["core/src", "app/src"] {
        for path in files(&root.join(folder)) {
            if let Some(code) = shipped(&path) {
                let relative =
                    path.strip_prefix(root).expect("inside the project").to_string_lossy().replace('\\', "/");
                sources.push((relative, code));
            }
        }
    }
    assert!(sources.len() > 50, "the sources did not load");
    let mut found = Vec::new();
    for (way, allowed, why) in WAYS_OUT {
        for (file, code) in &sources {
            if code.contains(way) && !allowed.contains(&file.as_str()) {
                found.push(format!("{file} uses {way} ({why}): route it through Tor, then list it here"));
            }
        }
    }
    assert!(found.is_empty(), "{found:#?}");
}

#[test]
fn code_after_a_test_module_is_read_too() {
    let source = "fn a() {}\n#[cfg(test)]\nmod tests {\n    fn t() { let x = TcpStream::connect(1); }\n}\nfn b() { TcpStream::connect(2); }\n";
    let kept = without_test_modules(source);
    assert!(kept.contains("fn b() { TcpStream::connect(2); }"));
    assert!(!kept.contains("connect(1)"));
    assert!(without_test_modules("x\n#[cfg(test)]\nmod tests;\ny").contains('y'));
}

/// A client that is not told its cryptography panics when it is built, and one that is told says whom it trusts.
#[test]
fn every_client_is_told_whom_to_trust() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("the project");
    let mut clients = 0;
    for folder in ["core/src", "app/src"] {
        for path in files(&root.join(folder)) {
            let Some(source) = shipped(&path) else { continue };
            for made in source.split("reqwest::Client::builder()").skip(1) {
                clients += 1;
                let chain = made.split([';', '}']).next().unwrap_or_default();
                assert!(chain.contains(".use_preconfigured_tls("), "{}: {chain}", path.display());
            }
        }
    }
    assert!(clients >= 3, "the search finds nothing: {clients}");
}

#[test]
fn the_list_itself_is_checked() {
    let code = "fn leak() { let s = std::net::TcpStream::connect(\"x:1\"); }";
    assert!(WAYS_OUT.iter().any(|(way, allowed, _)| code.contains(way) && !allowed.contains(&"app/src/mail_view.rs")));
}

/// WebKit and Chromium look up the names of links on a page before anyone clicks them, by the system's own resolver,
/// past Tor and past Quad9. Every page the app writes says not to.
#[test]
fn no_page_looks_up_the_names_of_its_links() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("the project");
    let mut pages = 0;
    for path in files(&root.join("app/src")) {
        let Some(code) = shipped(&path) else { continue };
        for (at, _) in code.match_indices("<!doctype html>") {
            pages += 1;
            let head = code.get(at..).and_then(|page| page.split("</head>").next()).unwrap_or_default();
            assert!(
                head.contains(r#"<meta http-equiv="x-dns-prefetch-control" content="off">"#),
                "{} writes a page that may look up its links' names",
                path.display()
            );
        }
    }
    assert!(pages >= 4, "only {pages} pages were found");
}

/// Blitz draws a mail's page and fetches nothing itself; its networking and its window are crates of their own, and
/// neither may come in by any dependency.
#[test]
fn blitz_comes_without_its_network() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("the project");
    let lock = fs::read_to_string(root.join("Cargo.lock")).expect("the lock file");
    assert!(lock.contains("name = \"blitz-dom\""), "Blitz is not in the lock file");
    for crate_name in ["blitz-net", "blitz-shell", "blitz"] {
        assert!(!lock.contains(&format!("name = \"{crate_name}\"\n")), "{crate_name} came in");
    }
}

/// Every host the shipped code names after `https://`, and whether the app connects to it. One it connects to has to be
/// in the guide people set their firewalls by.
const HOSTS: &[(&str, Reached)] = &[
    ("mail-api.proton.me", Reached::ByTheApp),
    ("mail-api.protonmailrmez3lotccipshtkleegetolb73fuirgj7r4o4vfu7ozyd.onion", Reached::ByTheApp),
    ("www.gravatar.com", Reached::ByProton),
    ("account.proton.me", Reached::InTheBrowser),
    ("proton.me", Reached::InTheBrowser),
    ("github.com", Reached::InTheBrowser),
    ("play.google.com", Reached::InTheBrowser),
    ("apps.apple.com", Reached::InTheBrowser),
    ("protonmail.ch", Reached::Never),
    ("api.protonmail.ch", Reached::Never),
    ("mail.invalid", Reached::Never),
    ("example.com", Reached::Never),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Reached {
    ByTheApp,
    /// Proton's image proxy fetches it.
    ByProton,
    /// A link the person opens.
    InTheBrowser,
    /// A name in a request, in a printout or in a sample.
    Never,
}

/// The hosts after each `https://` in code, with comments left out. One put together at run time has no name here.
fn hosts_in(code: &str) -> Vec<String> {
    let mut hosts = Vec::new();
    for line in code.lines().filter(|line| !line.trim_start().starts_with("//")) {
        for piece in line.split("https://").skip(1) {
            let host: String =
                piece.chars().take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-')).collect();
            if host.contains('.') {
                hosts.push(host);
            }
        }
    }
    hosts
}

fn guide() -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("the project");
    fs::read_to_string(root.join("docs/NETWORK.md")).expect("the guide to the network")
}

#[test]
fn every_host_in_the_code_is_known_and_the_guide_names_those_reached() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("the project");
    let mut seen = std::collections::BTreeSet::new();
    for folder in ["core/src", "app/src"] {
        for path in files(&root.join(folder)) {
            let Some(code) = shipped(&path) else { continue };
            for host in hosts_in(&code) {
                assert!(
                    HOSTS.iter().any(|(known, _)| *known == host),
                    "{} names {host}: say in HOSTS who reaches it, and in docs/NETWORK.md if the app does",
                    path.display()
                );
                seen.insert(host);
            }
        }
    }
    let guide = guide();
    for (host, reached) in HOSTS {
        assert!(seen.contains(*host), "{host} is no longer in the code: take it out of HOSTS");
        if matches!(reached, Reached::ByTheApp | Reached::ByProton) {
            assert!(guide.contains(&format!("`{host}`")), "docs/NETWORK.md does not name {host}");
        }
    }
}

#[test]
fn hosts_are_read_from_code_and_not_from_comments() {
    let code = "// https://comment.example\nlet a = \"https://one.example/path\"; let b = \"https://two.example\";\nformat!(\"https://{host}\")";
    assert_eq!(hosts_in(code), ["one.example", "two.example"]);
}

#[test]
fn the_guide_names_every_dns_server_with_its_addresses() {
    use pm_light_core::dns::server::{CLOUDFLARE, GOOGLE, OPENDNS, QUAD9};
    let guide = guide();
    for service in [&QUAD9, &CLOUDFLARE, &GOOGLE, &OPENDNS] {
        let row = guide.lines().find(|line| line.contains(&format!("`{}`", service.host))).expect("a row of its own");
        for address in service.addresses() {
            assert!(row.contains(&format!("`{}`", address.ip())), "the row of {} lacks {}", service.name, address.ip());
        }
        assert_eq!(row.matches('`').count(), 2 + 2 * service.addresses().len(), "{} has too many", service.name);
    }
}

#[test]
fn the_guide_names_the_page_of_protons_check() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("the project");
    let code = fs::read_to_string(root.join("app/src/verify.rs")).expect("the page's source");
    let host = code
        .split("const PAGE_HOST: &str = \"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .expect("the page's host");
    assert!(guide().contains(&format!("`{host}`")), "docs/NETWORK.md does not name {host}");
}
