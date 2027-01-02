//! A letter from the composer's state to what each recipient opens, against a Proton on this machine that keeps the
//! draft and its files as the real one does. Every body and file is opened with that recipient's own key or password.

use super::*;
use crate::{
    crypto::{RawSessionKey, engine, session_key::Algorithm, tests as keys, theirs::tests as their_keys},
    html,
    model::OutgoingFile,
    service::tests::{finishes, signed_in_at},
    test_server::{Request, Server, serve_whole},
};
use parking_lot::Mutex;
use std::{collections::BTreeMap, sync::Arc};

const PNG: &[u8] = b"\x89PNG\r\n\x1a\nnot much of a picture";
const PASSWORD: &str = "\u{43f}\u{430}\u{440}\u{43e}\u{43b}\u{44c}, agreed by phone";

#[derive(Clone)]
struct Kept {
    form: BTreeMap<String, Vec<u8>>,
}

impl Kept {
    fn text(&self, name: &str) -> String {
        String::from_utf8(self.form[name].clone()).unwrap()
    }

    fn as_json(&self, id: &str) -> Value {
        json!({
            "ID": id, "Name": self.text("Filename"), "Size": self.form["DataPacket"].len(),
            "MIMEType": self.text("MIMEType"), "Disposition": self.text("Disposition"),
            "KeyPackets": STANDARD.encode(&self.form["KeyPackets"]), "Signature": "signed",
            "Headers": {"content-id": format!("<{}>", self.text("ContentID"))},
        })
    }
}

/// What Proton holds of the one draft.
#[derive(Default)]
struct Proton {
    draft: Value,
    /// How many drafts were made, each by a save that named none.
    made: usize,
    files: BTreeMap<String, Kept>,
    uploads: usize,
    /// The files there were when the letter went, and what it went with.
    sent: Option<(BTreeMap<String, Kept>, Value)>,
    recipients: BTreeMap<String, Value>,
    /// How many more uploads to let through before one fails.
    uploads_left: Option<usize>,
    refuse_to_send: bool,
    /// The letter goes, and the answer that says so does not come.
    lose_the_answer: bool,
    /// What one request is answered with: its method, its path and the code.
    answer_once: Option<(&'static str, &'static str, i64)>,
}

impl Proton {
    fn answer(&mut self, request: &Request) -> (u16, String) {
        let path = request.path.split('?').next().unwrap();
        if let Some((_, _, code)) = self.answer_once.take_if(|(method, of, _)| *method == request.method && *of == path)
        {
            return (422, format!(r#"{{"Code":{code},"Error":"no"}}"#));
        }
        let reply = match (request.method.as_str(), path) {
            ("PUT", "/mail/v4/messages/draft") if self.sent.is_some() => {
                return (422, r#"{"Code":15034,"Error":"Message already sent"}"#.into());
            }
            ("POST", "/mail/v4/messages") | ("PUT", "/mail/v4/messages/draft") => {
                self.made += usize::from(request.method == "POST");
                self.draft = request.json();
                let files: Vec<Value> = self.files.iter().map(|(id, file)| file.as_json(id)).collect();
                json!({"Code": 1000, "Message": {"ID": "draft", "Attachments": files}})
            }
            ("POST", "/mail/v4/attachments") => {
                if self.uploads_left == Some(0) {
                    self.uploads_left = None;
                    return (422, r#"{"Code":2000,"Error":"no"}"#.into());
                }
                self.uploads_left = self.uploads_left.map(|left| left - 1);
                self.uploads += 1;
                let (id, file) = (format!("file-{}", self.uploads), Kept { form: request.form() });
                let reply = json!({"Code": 1000, "Attachment": file.as_json(&id)});
                self.files.insert(id, file);
                reply
            }
            ("DELETE", path) if path.starts_with("/mail/v4/attachments/") => {
                assert!(request.path.ends_with("?MessageID=draft"), "{}", request.path);
                assert!(self.files.remove(path.rsplit('/').next().unwrap()).is_some(), "there was no such file");
                json!({"Code": 1000})
            }
            ("GET", "/core/v4/keys/all") => {
                let email = request.path.split("Email=").nth(1).unwrap().replace("%40", "@").replace("%2B", "+");
                self.recipients.get(&email).cloned().unwrap_or_else(|| their_keys::answer(&[], false))
            }
            ("GET", "/auth/v4/modulus") => {
                json!({"Code": 1000, "ModulusID": "modulus", "Modulus": keys::signed_modulus()})
            }
            ("POST", "/mail/v4/messages/draft") => {
                if std::mem::take(&mut self.refuse_to_send) {
                    return (422, r#"{"Code":2000,"Error":"no"}"#.into());
                }
                self.sent = Some((self.files.clone(), request.json()));
                if std::mem::take(&mut self.lose_the_answer) {
                    return (504, String::new());
                }
                json!({"Code": 1000})
            }
            ("POST", "/mail/v4/messages/draft/cancel_send") if self.sent.take().is_some() => json!({"Code": 1000}),
            _ => return (404, r#"{"Code":2501,"Error":"unknown"}"#.into()),
        };
        (200, reply.to_string())
    }
}

struct Post {
    service: Arc<Service>,
    proton: Arc<Mutex<Proton>>,
    /// The sender's public key.
    key: String,
    _server: Server,
}

fn post() -> Post {
    let proton = Arc::new(Mutex::new(Proton::default()));
    let answering = proton.clone();
    let server = serve_whole(move |request, _| Some(answering.lock().answer(request)));
    let service = signed_in_at(&server.base);
    let key = keys::unlock_example(&*service.crypto);
    service.addresses.write().push(Address {
        id: keys::ADDRESS.into(),
        email: "me@proton.me".into(),
        display_name: "\u{42f} \u{438} \"\u{43a}\u{430}\u{432}\u{44b}\u{447}\u{43a}\u{438}\"".into(),
        signature: String::new(),
        can_send: true,
    });
    Post { service, proton, key, _server: server }
}

impl Post {
    /// Someone at Proton, who can open what comes to this address.
    fn at_proton(&self, email: &str) -> Arc<dyn crate::crypto::Crypto> {
        let theirs = engine();
        let key = keys::unlock_example(&*theirs);
        let row = their_keys::answer(&[(3, &key)], true);
        self.proton.lock().recipients.insert(email.into(), row);
        theirs
    }

    fn file(&self, name: &str, mime: &str, data: &[u8]) -> OutgoingFile {
        let staged_id = self.service.stage_file(data.to_vec());
        OutgoingFile { name: name.into(), mime: mime.into(), size: data.len() as u64, staged_id }
    }

    fn send(&self, state: &ComposeState, options: SendOptions) -> Result<String> {
        self.send_from(&mut state.clone(), options)
    }

    fn save(&self, state: &ComposeState) -> Result<SavedDraft> {
        self.save_from(&mut state.clone())
    }

    /// As the composer does: the letter it keeps learns of its draft.
    fn send_from(&self, state: &mut ComposeState, options: SendOptions) -> Result<String> {
        let (service, mut letter) = (self.service.clone(), state.clone());
        let (sent, letter) = finishes(async move { (service.send_composed(&mut letter, options).await, letter) });
        *state = letter;
        sent
    }

    fn save_from(&self, state: &mut ComposeState) -> Result<SavedDraft> {
        let (service, mut letter) = (self.service.clone(), state.clone());
        let (saved, letter) = finishes(async move { (service.save_draft(&mut letter).await, letter) });
        *state = letter;
        saved
    }

    fn sent(&self) -> Sent {
        let (files, mut body) = self.proton.lock().sent.clone().expect("nothing was sent");
        assert_eq!(body["Packages"].as_array().unwrap().len(), 1);
        Sent { files, package: body["Packages"][0].take(), body }
    }

    /// What the draft on the server says, opened with the sender's key and their signature checked.
    fn draft(&self) -> String {
        let armored = self.proton.lock().draft["Message"]["Body"].as_str().unwrap().to_string();
        let opened =
            self.service.crypto.decrypt_message(&armored, keys::ADDRESS, std::slice::from_ref(&self.key)).unwrap();
        assert_eq!(opened.signature, crate::crypto::SignatureStatus::Valid);
        text_of(&opened.data)
    }

    fn names_on_server(&self) -> Vec<String> {
        self.proton.lock().files.values().map(|file| file.text("Filename")).collect()
    }
}

struct Sent {
    files: BTreeMap<String, Kept>,
    package: Value,
    body: Value,
}

/// A letter as one person opened it: its body, and its files by name.
type Opened = (String, BTreeMap<String, Vec<u8>>);

/// OpenPGP carries text with both characters at the end of a line.
fn text_of(body: &[u8]) -> String {
    let text = String::from_utf8(body.to_vec()).unwrap();
    assert_eq!(text.matches('\n').count(), text.matches("\r\n").count());
    text.replace("\r\n", "\n")
}

fn bytes(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap_or_else(|| panic!("not there: {value}"))).unwrap()
}

impl Sent {
    fn opened(&self, body: &[u8], mut file: impl FnMut(&str, &[u8]) -> Vec<u8>) -> Opened {
        let files = self.files.iter().map(|(id, kept)| (kept.text("Filename"), file(id, &kept.form["DataPacket"])));
        (text_of(body), files.collect())
    }

    fn at_proton(&self, email: &str, theirs: &dyn crate::crypto::Crypto) -> Opened {
        let entry = &self.package["Addresses"][email];
        assert_eq!(entry["Type"], 1, "{email}");
        assert_eq!(entry["Signature"], 1, "{email}");
        let open =
            |packets: &Value, data: &[u8]| theirs.decrypt_attachment(&bytes(packets), data, keys::ADDRESS).unwrap();
        let body = open(&entry["BodyKeyPacket"], &bytes(&self.package["Body"]));
        self.opened(&body, |id, data| open(&entry["AttachmentKeyPackets"][id], data))
    }

    fn with_password(&self, email: &str) -> Opened {
        let entry = &self.package["Addresses"][email];
        assert_eq!(entry["Type"], 2, "{email}");
        let open = |packets: &Value, data: &[u8]| keys::open_with_password(&bytes(packets), data, PASSWORD);
        let body = open(&entry["BodyKeyPacket"], &bytes(&self.package["Body"]));
        self.opened(&body, |id, data| open(&entry["AttachmentKeyPackets"][id], data))
    }

    /// What Proton itself opens to hand the letter to other servers.
    fn in_the_clear(&self, email: &str) -> Opened {
        assert_eq!(self.package["Addresses"][email], json!({"Type": 4, "Signature": 0}), "{email}");
        let open = |key: &Value, data: &[u8]| {
            assert_eq!(key["Algorithm"], "aes256");
            keys::open_with_named_key(
                &RawSessionKey { key: bytes(&key["Key"]).into(), algorithm: Algorithm::Aes256 },
                data,
            )
        };
        let body = open(&self.package["BodyKey"], &bytes(&self.package["Body"]));
        self.opened(&body, |id, data| open(&self.package["AttachmentKeys"][id], data))
    }
}

/// A body with what people really write and paste: styles, a table, a list, a quote, a link, three scripts.
const RICH: &str = concat!(
    "<div style=\"font-family: Georgia, serif; font-size: 16px;\">\u{41f}\u{440}\u{438}\u{432}\u{435}\u{442}, <b>\u{43c}\u{438}\u{440}</b> &amp; <i>\u{434}\u{440}\u{443}\u{437}\u{44c}\u{44f}</i> 😀</div>",
    r#"<ul><li>one</li><li><u>two</u><ol><li>nested</li></ol></li></ul>"#,
    r#"<table border="1"><tr><td colspan="2">שלום مرحبا</td></tr><tr><td>日本語</td><td>1 &lt; 2</td></tr></table>"#,
    r#"<a href="https://example.com/?a=1&amp;b=2">link</a><pre>  kept   spaces"#,
    "\n\tand a tab</pre>",
    r#"<div class="protonmail_quote">Then they wrote:<blockquote>old</blockquote></div>"#,
);

fn letter(body: &str) -> ComposeState {
    let nothing = compose::compose_prepared(
        &["bob@example.org".into()],
        "\u{422}\u{435}\u{43c}\u{430}: «\u{43f}\u{43b}\u{430}\u{43d}» 😀 & \"more\"",
        "",
    );
    ComposeState { body: body.into(), ..nothing }
}

#[test]
fn everyone_opens_the_same_letter_whatever_way_it_reaches_them() {
    let post = post();
    let (alice, carol) = (post.at_proton("alice@proton.me"), post.at_proton("carol+list@pm.me"));
    let pdf: Vec<u8> = (0..300_000_u32).map(|n| n.to_le_bytes()[0] ^ n.to_le_bytes()[1]).collect();
    let files: Vec<(&str, &str, &[u8])> = vec![
        ("\u{414}\u{43e}\u{433}\u{43e}\u{432}\u{43e}\u{440} №5 (final).pdf", "application/pdf", &pdf),
        ("a \"quoted\" name.txt", "text/plain", b"line\r\nline\n"),
        ("empty.bin", "", b""),
    ];
    let state = ComposeState {
        to: "Alice <alice@proton.me>, bob@example.org".into(),
        cc: "carol+list@pm.me; Dave <dave@example.com>".into(),
        bcc: "eve@example.net, BOB@example.org".into(),
        files: files.iter().map(|(name, mime, data)| post.file(name, mime, data)).collect(),
        ..letter(RICH)
    };
    assert_eq!(post.send(&state, SendOptions::default()).unwrap(), "draft");

    let draft = post.proton.lock().draft["Message"].clone();
    let list = |name: &str| -> Vec<String> {
        draft[name].as_array().unwrap().iter().map(|one| one["Address"].as_str().unwrap().to_string()).collect()
    };
    assert_eq!(list("ToList"), ["alice@proton.me", "bob@example.org"]);
    assert_eq!(list("CCList"), ["carol+list@pm.me", "dave@example.com"]);
    assert!(list("BCCList").contains(&"eve@example.net".to_string()));
    assert_eq!(draft["Subject"], state.subject.as_str());
    assert_eq!(draft["MIMEType"], "text/html");
    assert_eq!(post.draft(), RICH, "the copy in Sent");

    let sent = post.sent();
    assert_eq!(sent.package["MIMEType"], "text/html");
    assert_eq!(sent.package["Type"], 1 | 4);
    let expected: BTreeMap<String, Vec<u8>> =
        files.iter().map(|(name, _, data)| ((*name).to_string(), data.to_vec())).collect();
    let letter = (RICH.to_string(), expected);
    assert!(sent.at_proton("alice@proton.me", &*alice) == letter, "alice");
    assert!(sent.at_proton("carol+list@pm.me", &*carol) == letter, "carol");
    for email in ["bob@example.org", "dave@example.com", "eve@example.net"] {
        assert!(sent.in_the_clear(email) == letter, "{email}");
    }
    assert_eq!(sent.files["file-3"].text("MIMEType"), "application/octet-stream");
    assert!(
        sent.files.values().all(|file| file.text("Disposition") == "attachment" && file.text("MessageID") == "draft")
    );
}

#[test]
fn a_letter_for_proton_alone_names_no_key_to_the_server() {
    let post = post();
    let alice = post.at_proton("alice@proton.me");
    let files = vec![post.file("a.txt", "text/plain", b"secret")];
    post.send(&ComposeState { to: "alice@proton.me".into(), files, ..letter(RICH) }, SendOptions::default()).unwrap();
    let sent = post.sent();
    assert_eq!(sent.package["Type"], 1);
    assert!(sent.package.get("BodyKey").is_none() && sent.package.get("AttachmentKeys").is_none());
    assert_eq!(sent.at_proton("alice@proton.me", &*alice).1["a.txt"], b"secret");
}

#[test]
fn a_password_keeps_the_letter_from_the_server_for_everyone_outside() {
    let post = post();
    let alice = post.at_proton("alice@proton.me");
    let files = vec![post.file("a.txt", "text/plain", b"secret")];
    let state = ComposeState { to: "alice@proton.me, bob@example.org".into(), files, ..letter(RICH) };
    let options = SendOptions {
        password: Some(PASSWORD.into()),
        password_hint: Some("the usual".into()),
        expires_in: Some(3600),
        deliver_at: Some(4_000_000_000),
        delay_seconds: Some(10),
        auto_save_contacts: Some(true),
        read_receipt: Some(true),
    };
    post.send(&state, options).unwrap();
    let sent = post.sent();
    assert_eq!(sent.package["Type"], 1 | 2);
    assert!(sent.package.get("BodyKey").is_none() && sent.package.get("AttachmentKeys").is_none());
    let letter = (RICH.to_string(), BTreeMap::from([("a.txt".to_string(), b"secret".to_vec())]));
    assert_eq!(sent.at_proton("alice@proton.me", &*alice), letter);
    assert_eq!(sent.with_password("bob@example.org"), letter);
    let entry = &sent.package["Addresses"]["bob@example.org"];
    assert_eq!((&entry["PasswordHint"], &entry["Auth"]["ModulusID"]), (&json!("the usual"), &json!("modulus")));
    let wanted = json!({"Packages": [null], "ExpiresIn": 3600, "DeliveryTime": 4_000_000_000_u64,
        "DelaySeconds": 10, "AutoSaveContacts": 1});
    assert_eq!(sent.body, wanted);
    assert_eq!(post.proton.lock().draft["Message"]["Flags"], 65536);
}

#[test]
fn a_plain_letter_goes_out_as_written() {
    let post = post();
    let text = "Hi <b>not bold</b> & data:image/png;base64,AAAA\n\n> quoted\n  spaces";
    post.send(&ComposeState { plain: true, ..letter(text) }, SendOptions::default()).unwrap();
    let sent = post.sent();
    assert_eq!(sent.package["MIMEType"], "text/plain");
    assert_eq!(sent.in_the_clear("bob@example.org"), (text.to_string(), BTreeMap::new()));
}

#[test]
fn a_picture_in_the_text_goes_as_a_file_the_text_points_at() {
    let post = post();
    let alice = post.at_proton("alice@proton.me");
    let picture = format!("data:image/png;base64,{}", STANDARD.encode(PNG));
    let body = format!(r#"<p>Look: <img alt="a" src="{picture}" width="40"> and again <img src="{picture}"></p>"#);
    let state = ComposeState { to: "alice@proton.me, bob@example.org".into(), ..letter(&body) };
    post.send(&state, SendOptions::default()).unwrap();
    let sent = post.sent();
    assert_eq!(sent.files.len(), 1, "one picture twice is one file");
    let file = &sent.files["file-1"];
    assert_eq!((file.text("Disposition"), file.text("MIMEType")), ("inline".into(), "image/png".into()));
    let id = file.text("ContentID");
    let wanted = format!(r#"<p>Look: <img alt="a" src="cid:{id}" width="40"> and again <img src="cid:{id}"></p>"#);
    assert!(id.len() > 20, "{id}");
    for (text, files) in [sent.at_proton("alice@proton.me", &*alice), sent.in_the_clear("bob@example.org")] {
        assert_eq!(text, wanted);
        assert_eq!(files.into_values().collect::<Vec<_>>(), [PNG]);
    }
    assert_eq!(post.draft(), wanted);
}

#[test]
fn a_quoted_picture_from_the_web_points_at_the_web_again() {
    let post = post();
    let quoted = html::for_editor(&html::protect(r#"<img src="https://a.io/1.png?x=1&amp;y=2" alt="logo">"#).html);
    assert!(!quoted.contains(" src="), "the reader holds it back: {quoted}");
    post.send(&letter(&quoted), SendOptions::default()).unwrap();
    let (text, _) = post.sent().in_the_clear("bob@example.org");
    assert!(text.contains(r#" src="https://a.io/1.png?x=1&amp;y=2""#), "{text}");
    assert!(!text.contains("data-held"), "{text}");
}

#[test]
fn a_file_saved_with_the_draft_goes_out_once_and_opens() {
    let post = post();
    let state = ComposeState { files: vec![post.file("a.txt", "text/plain", b"one")], ..letter("x") };
    let saved = post.save(&state).unwrap();
    let state =
        ComposeState { draft_id: Some(saved.id), existing: saved.attachments, files: Vec::new(), ..letter("y") };
    post.send(&state, SendOptions::default()).unwrap();
    let sent = post.sent();
    assert_eq!(sent.in_the_clear("bob@example.org"), ("y".into(), BTreeMap::from([("a.txt".into(), b"one".to_vec())])));
}

#[test]
fn a_file_taken_out_of_a_saved_draft_leaves_the_server_too() {
    let post = post();
    let files = vec![post.file("keep.txt", "", b"keep"), post.file("private.txt", "", b"private")];
    let saved = post.save(&ComposeState { files, ..letter("x") }).unwrap();
    let existing: Vec<_> = saved.attachments.into_iter().filter(|file| file.name == "keep.txt").collect();
    let state = ComposeState { draft_id: Some(saved.id), existing, ..letter("x") };
    post.send(&state, SendOptions::default()).unwrap();
    let (_, files) = post.sent().in_the_clear("bob@example.org");
    assert_eq!(files.into_keys().collect::<Vec<_>>(), ["keep.txt"], "what was taken out must not be in the letter");
    // Saving alone does the same, once the letter is taken back and a draft again.
    post.proton.lock().sent = None;
    post.save(&ComposeState { existing: Vec::new(), ..state }).unwrap();
    assert!(post.names_on_server().is_empty());
}

#[test]
fn a_save_that_broke_off_among_its_files_can_be_tried_again() {
    let post = post();
    let files = vec![post.file("1.txt", "", b"1"), post.file("2.txt", "", b"2")];
    let state = ComposeState { draft_id: Some("draft".into()), files, ..letter("x") };
    post.proton.lock().uploads_left = Some(1);
    assert!(post.save(&state).is_err());
    let saved = post.save(&state).unwrap();
    assert_eq!(saved.attachments.len(), 2);
    assert_eq!(post.names_on_server(), ["1.txt", "2.txt"], "each file once");
}

#[test]
fn a_letter_refused_at_the_last_step_can_be_sent_again_with_its_files() {
    let post = post();
    let files = vec![post.file("1.txt", "", b"1")];
    let state = ComposeState { draft_id: Some("draft".into()), files, ..letter("x") };
    post.proton.lock().refuse_to_send = true;
    assert!(post.send(&state, SendOptions::default()).is_err());
    post.send(&state, SendOptions::default()).unwrap();
    let sent = post.sent();
    assert_eq!(sent.files.len(), 1);
    assert_eq!(sent.in_the_clear("bob@example.org").1["1.txt"], b"1");
    assert!(post.service.staged.lock().is_empty(), "a sent file is not kept in memory");
}

/// Each try that failed once its draft was made left that draft behind, and the next made another.
#[test]
fn a_new_letter_tried_again_stays_one_draft() {
    let post = post();
    let mut state = ComposeState { files: vec![post.file("1.txt", "", b"1")], ..letter("x") };
    post.proton.lock().uploads_left = Some(0);
    assert!(post.save_from(&mut state).is_err());
    assert_eq!(state.draft_id.as_deref(), Some("draft"), "the save failed after the draft was made");
    post.save_from(&mut state).unwrap();
    assert_eq!(post.proton.lock().made, 1);
}

#[test]
fn a_new_letter_sent_again_goes_from_the_same_draft() {
    let post = post();
    let mut state = letter("x");
    post.proton.lock().refuse_to_send = true;
    assert!(post.send_from(&mut state, SendOptions::default()).is_err());
    assert_eq!(state.draft_id.as_deref(), Some("draft"));
    post.send_from(&mut state, SendOptions::default()).unwrap();
    assert_eq!(post.proton.lock().made, 1);
}

/// The letter was sent, the app said that it was not, and every further try failed without a word of why.
#[test]
fn a_letter_that_went_without_an_answer_is_known_at_the_next_try() {
    let post = post();
    let mut state = letter("x");
    post.proton.lock().lose_the_answer = true;
    let first = post.send_from(&mut state, SendOptions::default());
    assert!(matches!(first, Err(Error::Api { status: 504, .. })), "{first:?}");
    let again = post.send_from(&mut state, SendOptions::default());
    assert!(matches!(again, Err(Error::AlreadySent)), "{again:?}");
    assert!(matches!(post.save_from(&mut state), Err(Error::AlreadySent)));
    assert_eq!(post.proton.lock().made, 1);
}

#[test]
fn proton_says_that_a_letter_went_in_another_way_to_each_request() {
    let (messages, files) = ("/mail/v4/messages/draft", "/mail/v4/attachments");
    let ways =
        [("PUT", messages, [15034, 2500].as_slice()), ("POST", files, &[11114, 11109]), ("POST", messages, &[2500])];
    for (method, path, its_own) in ways {
        for code in [15034, 2500, 11114, 11109, 15033, 2501] {
            let post = post();
            let state = ComposeState {
                draft_id: Some("draft".into()),
                files: vec![post.file("1.txt", "", b"1")],
                ..letter("x")
            };
            post.proton.lock().answer_once = Some((method, path, code));
            let sent = post.send(&state, SendOptions::default());
            assert!(sent.is_err());
            assert_eq!(matches!(sent, Err(Error::AlreadySent)), its_own.contains(&code), "{method} {path}: {code}");
        }
    }
}

#[test]
fn someone_at_proton_whose_keys_cannot_be_used_is_never_written_to_in_the_clear() {
    let post = post();
    for keys in [vec![], vec![(1, post.key.as_str())], vec![(3, "not a key")], vec![(5, post.key.as_str())]] {
        let row = their_keys::answer(&keys, true);
        post.proton.lock().recipients.insert("alice@proton.me".into(), row);
        let state = ComposeState { to: "alice@proton.me, bob@example.org".into(), ..letter("secret") };
        assert!(post.send(&state, SendOptions::default()).is_err());
        assert!(post.proton.lock().sent.is_none());
    }
}

#[test]
fn someone_at_proton_who_turned_encryption_off_gets_ordinary_mail() {
    let post = post();
    let row = their_keys::answer(&[(7, &post.key)], true);
    post.proton.lock().recipients.insert("alice@proton.me".into(), row);
    post.send(&ComposeState { to: "alice@proton.me".into(), ..letter("x") }, SendOptions::default()).unwrap();
    assert_eq!(post.sent().in_the_clear("alice@proton.me").0, "x");
}

#[test]
fn a_file_called_inline_but_not_in_the_text_is_a_file() {
    let file = |content_id: Option<&str>| crate::model::Attachment {
        id: "1".into(),
        name: "contract.pdf".into(),
        size: 1,
        mime: "application/pdf".into(),
        key_packets: String::new(),
        signed: false,
        signature: None,
        inline: true,
        content_id: content_id.map(str::to_string),
        previewable: false,
    };
    let inline_after = |content_id, body: &str, shown: &str| {
        let mut files = [file(content_id)];
        crate::service::images::settle_inline(&mut files, body, shown);
        files[0].inline
    };
    assert!(!inline_after(None, "<p>see below</p>", "<p>see below</p>"), "Apple's Mail sends a PDF so");
    assert!(!inline_after(Some("a@b"), "<p>x</p>", "<p>x</p>"), "named, but never shown");
    assert!(!inline_after(Some("a@b"), r#"<img src="cid:a@b">"#, r#"<img src="cid:a@b">"#), "could not be shown");
    assert!(inline_after(Some("a@b"), r#"<img src="cid:a@b">"#, r#"<img src="data:image/png;base64,AA==">"#));
}

#[test]
fn a_draft_opened_again_carries_its_picture_once() {
    let post = post();
    let picture = format!(r#"<img src="data:image/png;base64,{}">"#, STANDARD.encode(PNG));
    post.send(&ComposeState { files: vec![post.file("a.txt", "", b"a")], ..letter(&picture) }, SendOptions::default())
        .unwrap();
    // Sending taken back: Proton gives the letter as a draft, and the reader puts the picture in its text.
    let (files, armored) = {
        let mut proton = post.proton.lock();
        proton.sent = None;
        let files: Vec<Value> = proton.files.iter().map(|(id, file)| file.as_json(id)).collect();
        (files, proton.draft["Message"]["Body"].clone())
    };
    let data = post.proton.lock().files["file-2"].form["DataPacket"].clone();
    let material = serde_json::from_value::<Vec<api::ApiAttachment>>(json!(files)).unwrap();
    let mut attachments: Vec<_> = material.iter().map(api::to_attachment).collect();
    let packets = STANDARD.decode(&attachments[1].key_packets).unwrap();
    assert_eq!(post.service.crypto.decrypt_attachment(&packets, &data, keys::ADDRESS).unwrap(), PNG);
    let body = post.draft();
    assert!(armored.is_string() && body.contains("cid:"));
    crate::service::images::settle_inline(&mut attachments, &body, &picture);
    let mut message = crate::service::tests::a_message();
    message.html = true;
    message.safe_body = picture;
    message.attachments = attachments;
    message.meta.to = vec![crate::model::Address { name: None, email: "bob@example.org".into() }];
    let labels = serde_json::from_value(json!({
        "dateTime": "", "forwarded": "", "from": "", "date": "", "subject": "", "to": ""
    }))
    .unwrap();
    let state = compose::compose_from(ComposeMode::Draft, Some(&message), &[], &labels);
    assert_eq!(state.existing.iter().map(|file| file.name.as_str()).collect::<Vec<_>>(), ["a.txt"]);
    let state = ComposeState { draft_id: Some("draft".into()), ..state };
    post.send(&state, SendOptions::default()).unwrap();
    let (_, files) = post.sent().in_the_clear("bob@example.org");
    assert_eq!(files.into_keys().collect::<Vec<_>>(), ["a.txt", "picture-1.png"]);
}

fn own(id: &str, email: &str, signature: &str, can_send: bool) -> Address {
    Address { id: id.into(), email: email.into(), display_name: String::new(), signature: signature.into(), can_send }
}

fn labels() -> ComposeLabels {
    serde_json::from_value(json!({
        "dateTime": "", "forwarded": "", "from": "", "date": "", "subject": "", "to": ""
    }))
    .unwrap()
}

#[test]
fn a_letter_goes_only_from_an_address_that_may_send_and_has_its_keys() {
    let post = post();
    let me = post.service.addresses.read()[0].clone();
    *post.service.addresses.write() =
        vec![own(keys::ADDRESS, "closed@proton.me", "", false), own("no keys here", "keyless@proton.me", "", true), me];
    let picked = |email: Option<&str>| post.service.pick_sender(email).map(|address| address.email).ok();
    for nobody_named in [None, Some("")] {
        assert_eq!(picked(nobody_named).as_deref(), Some("me@proton.me"));
    }
    assert_eq!(picked(Some("ME@proton.me")).as_deref(), Some("me@proton.me"));
    for refused in ["closed@proton.me", "keyless@proton.me", "someone@else.org"] {
        assert_eq!(picked(Some(refused)), None, "{refused}");
    }
}

#[test]
fn what_the_camera_wrote_stays_home_only_when_the_account_asks() {
    let post = post();
    let mut plain = std::io::Cursor::new(Vec::new());
    image::RgbImage::new(8, 8).write_to(&mut plain, image::ImageFormat::Jpeg).unwrap();
    let mut photo = plain.into_inner();
    // A comment of nine bytes, its own length among them, right after the start of the file.
    photo.splice(2..2, *b"\xff\xfe\x00\x09at home");
    let told = |data: &[u8]| data.windows(7).any(|window| window == b"at home");
    assert!(told(&photo));
    // Pasted into the text, and beside it as a file, which is also how one of a forwarded mail goes.
    let pasted = format!(r#"<p><img src="data:image/jpeg;base64,{}"></p>"#, STANDARD.encode(&photo));
    for remove_metadata in [true, false] {
        post.service.habits.write().remove_metadata = remove_metadata;
        let files = vec![post.file("photo.jpg", "image/jpeg", &photo)];
        let state = ComposeState { to: "bob@example.org".into(), files, ..letter(&pasted) };
        post.send(&state, SendOptions::default()).unwrap();
        let (_, received) = post.sent().in_the_clear("bob@example.org");
        assert_eq!(received.len(), 2, "one in the text and one beside it");
        for (name, data) in received {
            assert_eq!(told(&data), !remove_metadata, "{name}");
            assert_eq!(image::load_from_memory(&data).unwrap().width(), 8);
        }
        post.proton.lock().files.clear();
    }
}

#[test]
fn a_new_letter_is_as_the_account_asks_and_an_answer_as_the_mail_it_answers() {
    let post = post();
    for (id, html) in [("other", true), ("text", false), ("rich", true)] {
        let mut message = crate::service::tests::a_message();
        message.meta.id = id.into();
        message.html = html;
        message.safe_body = format!("<p>{id}</p>");
        message.body = id.into();
        post.service.keep_message(Arc::new(message));
    }
    let begun = |mode, id: Option<&'static str>| {
        let service = post.service.clone();
        finishes(async move { service.compose(mode, id, &labels()).await }).unwrap()
    };
    for plain_drafts in [true, false] {
        post.service.habits.write().plain_drafts = plain_drafts;
        assert_eq!(post.service.new_letters_are_plain(), plain_drafts);
        assert_eq!(begun(ComposeMode::New, None).plain, plain_drafts);
        for (id, plain) in [("text", true), ("rich", false)] {
            let answer = begun(ComposeMode::Reply, Some(id));
            assert_eq!(answer.plain, plain, "{id}");
            assert_eq!(answer.parent_id.as_deref(), Some(id));
            assert!(answer.body.contains(id), "the mail that was asked for is quoted: {}", answer.body);
        }
    }
}

#[test]
fn the_accounts_font_begins_a_new_letter_and_leaves_a_draft_as_it_was() {
    let post = post();
    {
        let mut habits = post.service.habits.write();
        habits.plain_drafts = false;
        habits.font_face = Some("georgia".into());
        habits.font_size = Some(20);
    }
    let mut message = crate::service::tests::a_message();
    message.meta.id = "saved".into();
    message.html = true;
    message.safe_body = "<div>written before</div>".into();
    post.service.keep_message(Arc::new(message));
    let begun = |mode, id: Option<&'static str>| {
        let service = post.service.clone();
        finishes(async move { service.compose(mode, id, &labels()).await }).unwrap().body
    };
    assert!(begun(ComposeMode::New, None).contains("20px"));
    assert!(!begun(ComposeMode::Draft, Some("saved")).contains("20px"));
}

#[test]
fn a_letter_changes_its_signature_with_its_address() {
    let post = post();
    *post.service.addresses.write() =
        vec![own("1", "me@proton.me", "<b>Me</b>", true), own("2", "work@proton.me", "<i>Work</i>", true)];
    let body = r#"<div>Hello</div><div class="protonmail_signature_block">old</div>"#;
    let body = compose::replace_signature(body, "<b>Me</b>");
    for (proton_footer, footer, wanted) in [(true, "Sent with {link}", true), (true, "", false), (false, "Sent", false)]
    {
        post.service.habits.write().proton_footer = proton_footer;
        let html = post.service.switch_signature(&body, "work@proton.me", footer);
        assert!(html.contains("<div>Hello</div>") && html.contains("<i>Work</i>"), "{html}");
        assert!(!html.contains("<b>Me</b>"), "{html}");
        assert_eq!(html.contains("Proton Mail</a>"), wanted, "{html}");
        assert_eq!(html, compose::replace_signature(&body, &post.service.signing_addresses(footer)[1].signature));

        let mine = &post.service.signing_addresses(footer)[0].signature;
        let before = compose::plain::replace_signature("Hello", "", mine);
        assert!(before.contains("Me"), "{before}");
        let text = post.service.switch_plain_signature(&before, Some("me@proton.me"), "work@proton.me", footer);
        assert!(!text.contains("Me"), "{text}");
        assert!(text.starts_with("Hello") && text.contains("Work"), "{text}");
        assert_eq!(text.contains("Sent"), wanted, "{text}");
    }
}

#[test]
fn a_filter_is_written_out_in_sieve() {
    let filter = SimpleFilter {
        field: "subject".into(),
        value: "invoice".into(),
        target: Some("archive".into()),
        mark_read: true,
        star: false,
    };
    let script = post().service.build_sieve(&filter);
    assert!(script.contains("invoice"), "{script}");
    assert_eq!(script, sieve::build_sieve(&filter));
}

#[test]
fn each_person_is_written_to_once_and_no_time_is_named_for_none() {
    let post = post();
    let mut mail = compose::to_outgoing(&letter("x"), SendOptions::default()).unwrap();
    mail.to = vec!["bob@example.org".into(), " bob@example.org ".into(), String::new(), " ".into()];
    mail.cc = vec!["bob@example.org".into(), "eve@example.org".into()];
    (mail.delay_seconds, mail.expires_in) = (Some(0), Some(0));
    let service = post.service.clone();
    finishes(async move { service.send(&mut mail).await }).unwrap();
    let sent = post.sent();
    let written_to: Vec<&String> = sent.package["Addresses"].as_object().unwrap().keys().collect();
    assert_eq!(written_to, ["bob@example.org", "eve@example.org"]);
    assert_eq!(sent.body, json!({"Packages": [null]}));
}

#[test]
fn a_letter_to_nobody_does_not_leave() {
    let post = post();
    let mut mail = compose::to_outgoing(&letter("x"), SendOptions::default()).unwrap();
    mail.to = vec![" ".into()];
    let service = post.service.clone();
    assert!(finishes(async move { service.send(&mut mail).await }).is_err());
    assert!(post.proton.lock().draft.is_null(), "not even a draft is made");
}

#[test]
fn a_letter_is_taken_back_at_the_server_or_the_person_is_told() {
    let post = post();
    let id = post.send(&letter("x"), SendOptions::default()).unwrap();
    let cancelled = || {
        let (service, id) = (post.service.clone(), id.clone());
        finishes(async move { service.cancel_send(&id).await })
    };
    cancelled().unwrap();
    assert!(post.proton.lock().sent.is_none());
    assert!(cancelled().is_err(), "too late is said, not hidden");
}

/// Opened as a draft, the letter was kept as one, and came up as that draft again once it was in the inbox. Taken back,
/// it is a draft again, not the letter that went.
#[test]
fn a_letter_is_read_anew_once_it_went_or_was_taken_back() {
    let post = post();
    let id = post.save(&letter("x")).unwrap().id;
    let read = || {
        let mut message = crate::service::tests::a_message();
        message.meta.id.clone_from(&id);
        post.service.keep_message(Arc::new(message));
        assert!(post.service.kept_message(&id).is_some());
    };
    read();
    post.send(&ComposeState { draft_id: Some(id.clone()), ..letter("x") }, SendOptions::default()).unwrap();
    assert!(post.service.kept_message(&id).is_none(), "the draft of a letter that went");
    read();
    let (service, sent) = (post.service.clone(), id.clone());
    finishes(async move { service.cancel_send(&sent).await }).unwrap();
    assert!(post.service.kept_message(&id).is_none(), "the letter that was taken back");
}

/// A DNS server on this machine, which knows one domain that takes mail and one that says it takes none.
#[test]
fn a_domain_is_asked_whether_it_takes_mail() {
    use hickory_proto::{
        op::{Message, OpCode},
        rr::{Name, RData, Record, RecordType, rdata::MX},
    };
    let socket = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    let way = crate::dns::server::Server::Own(crate::dns::server::Own::Plain(socket.local_addr().unwrap()));
    std::thread::spawn(move || {
        let mut room = [0; 4096];
        while let Ok((length, from)) = socket.recv_from(&mut room) {
            let asked = Message::from_vec(&room[..length]).unwrap();
            let mut reply = Message::response(asked.metadata.id, OpCode::Query);
            let query = asked.queries[0].clone();
            let host = if query.name().to_ascii().starts_with("takes") { "mx.example.org." } else { "." };
            if query.query_type() == RecordType::MX {
                let rdata = RData::MX(MX::new(10, Name::from_ascii(host).unwrap()));
                reply.add_answers([Record::from_rdata(query.name().clone(), 60, rdata)]);
            }
            reply.add_query(query);
            socket.send_to(&reply.to_vec().unwrap(), from).unwrap();
        }
    });
    let service =
        Service::undecided("http://127.0.0.1:1", Arc::new(crate::service::tests::Memory::default()), Box::new(|_| {}));
    service.choose_way(&crate::client::Way::Direct(way)).unwrap();
    let takes = |domain: &'static str| {
        let service = service.clone();
        finishes(async move { service.domain_accepts_mail(domain).await }).unwrap()
    };
    assert!(takes("takes.example.org"));
    assert!(!takes("refuses.example.org"));
}
