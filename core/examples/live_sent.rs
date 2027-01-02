//! What Proton answers about a letter that went already, asked on the real server: when it is saved, given a file,
//! sent or thrown away once more, and whether the app then knows it for sent (`service/sending.rs`). Its web client and
//! its apps name different codes for that.
//!
//! One letter, from CI's test account to that same address and to nobody else. It runs only with `LIVE_SESSION`, never
//! with the app's own session, and never renews it. Each request is asked once. Its output is public: numbers and
//! yes or no. At the end the letter is in the trash.

use base64::{Engine, engine::general_purpose::STANDARD};
use pm_light_core::{
    AuthStep, Client, Error, PROTON_API, Service, Session, SessionStore,
    compose::{self, ComposeState, SendOptions},
    model::{ListOptions, MessageChanges, OutgoingFile},
};
use reqwest::{
    Method,
    multipart::{Form, Part},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    io::Write as _,
    process::ExitCode,
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use zeroize::Zeroizing;

const WAIT_ROUNDS: u32 = 10;
const WAIT_STEP: Duration = Duration::from_secs(30);
/// The codes the app takes for "it went already", as in `service/sending.rs`.
const SAVING: &[i64] = &[15034, 2500];
const FILING: &[i64] = &[11114, 11109];
const SENDING: &[i64] = &[2500];

/// A line of the report, to the terminal that runs this; a closed one is no reason to stop.
fn say(text: &str) {
    let _ = writeln!(std::io::stdout().lock(), "{text}");
}

struct Borrowed(Zeroizing<String>);

impl SessionStore for Borrowed {
    fn load(&self) -> Option<String> {
        Some(self.0.to_string())
    }
    fn save(&self, _: &str) {}
    fn clear(&self) {}
}

#[derive(Deserialize)]
struct Saved {
    session: Session,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Reply {
    message: Stored,
}

/// A message as Proton keeps it: what is asked again is made of its own parts, and so is in order.
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Stored {
    subject: String,
    sender: Value,
    to_list: Value,
    body: String,
    #[serde(rename = "MIMEType")]
    mime: String,
    attachments: Vec<StoredFile>,
}

#[derive(Deserialize)]
struct StoredFile {
    #[serde(rename = "ID")]
    id: String,
    #[serde(rename = "KeyPackets")]
    key_packets: String,
}

struct Report {
    failed: usize,
}

impl Report {
    fn check(&mut self, what: &str, holds: bool) {
        self.failed += usize::from(!holds);
        say(&format!("{} {what}", if holds { "yes" } else { "NO " }));
    }

    /// What one request was answered, and whether the app would know from it that the letter went.
    fn answer<T>(&mut self, what: &str, result: &Result<T, Error>, known: &[i64]) {
        let code = match result {
            Ok(_) => {
                say(&format!("    {what}: accepted"));
                None
            }
            Err(Error::Api { status, code, .. }) => {
                say(&format!("    {what}: HTTP {status}, code {code}"));
                Some(*code)
            }
            Err(error) => {
                say(&format!("    {what}: {}", error.kind()));
                None
            }
        };
        self.check(
            &format!("{what} is refused with a code the app knows"),
            code.is_some_and(|code| known.contains(&code)),
        );
    }
}

/// An error's own text may hold an address.
fn at(step: &'static str) -> impl Fn(Error) -> String {
    move |error| format!("{step}: {}", error.kind())
}

/// The letter as it was when it went, already a draft with its file: what the app holds when no answer came.
async fn send_one(service: &Service, own: &str, subject: &str) -> Result<(ComposeState, String), String> {
    let data = b"a file of the check".to_vec();
    let size = u64::try_from(data.len()).unwrap_or_default();
    let file =
        OutgoingFile { name: "check.txt".into(), mime: "text/plain".into(), size, staged_id: service.stage_file(data) };
    let mut letter = ComposeState {
        from: Some(own.to_string()),
        files: vec![file],
        ..compose::compose_prepared(&[own.to_string()], subject, "A check of PM Light.")
    };
    let draft = service.save_draft(&mut letter).await.map_err(at("saving the draft"))?;
    letter.existing = draft.attachments;
    letter.files.clear();
    let id = service.send_composed(&mut letter.clone(), choices()).await.map_err(at("sending"))?;
    say("one letter was sent, from the test account to itself");
    Ok((letter, id))
}

fn choices() -> SendOptions {
    SendOptions { auto_save_contacts: Some(false), ..Default::default() }
}

/// How many letters of this subject are in the inbox, once there is one and another had time to follow.
async fn arrived(service: &Service, subject: &str) -> Result<usize, String> {
    let options = ListOptions { limit: Some(15), ..Default::default() };
    let mut before = 0;
    for _ in 0..WAIT_ROUNDS {
        tokio::time::sleep(WAIT_STEP).await;
        let list = service.list("inbox", &options).await.map_err(at("reading the inbox"))?;
        let count = list.iter().filter(|one| one.subject == subject).count();
        if before > 0 {
            return Ok(count);
        }
        before = count;
    }
    Ok(before)
}

/// The requests the app makes of a letter, each by itself: in the app the save comes first, and its refusal ends it.
async fn ask_again(client: &Client, id: &str, own: &str, report: &mut Report) -> Result<(), String> {
    let path = format!("/mail/v4/messages/{id}");
    let message = client.get::<Reply>(&path).await.map_err(at("reading the letter"))?.message;
    let file = message.attachments.first().ok_or("the letter has no file")?;
    let fetched = client.fetch(&format!("/mail/v4/attachments/{}", file.id)).await;
    let data = fetched.map_err(at("reading its file"))?.0;
    let keys = STANDARD.decode(&file.key_packets).map_err(|_| "the file's key does not read")?;

    let saved = json!({
        "Message": {
            "Subject": message.subject,
            "Sender": message.sender,
            "ToList": message.to_list,
            "CCList": [],
            "BCCList": [],
            "Body": message.body,
            "MIMEType": message.mime,
            "Unread": 0,
        },
        "AttachmentKeyPackets": [],
    });
    report.answer("saving it", &client.put::<Value>(&path, saved).await, SAVING);

    let form = || {
        Form::new()
            .text("Filename", "check.txt")
            .text("MessageID", id.to_string())
            .text("MIMEType", "text/plain")
            .text("ContentID", "")
            .text("Disposition", "attachment")
            .part("KeyPackets", Part::bytes(keys.clone()).file_name("blob"))
            .part("DataPacket", Part::bytes(data.clone()).file_name("blob"))
    };
    report.answer("a file for it", &client.upload::<Value>("/mail/v4/attachments", &form).await, FILING);

    // Its file's packets stand for the text's: both are encrypted alike, for this same account.
    let mut keys_of_files = serde_json::Map::new();
    keys_of_files.insert(file.id.clone(), json!(file.key_packets));
    let entry =
        json!({"Type": 1, "Signature": 0, "BodyKeyPacket": file.key_packets, "AttachmentKeyPackets": keys_of_files});
    let mut addresses = serde_json::Map::new();
    addresses.insert(own.to_string(), entry);
    let package = json!({"Addresses": addresses, "Type": 1, "MIMEType": message.mime, "Body": STANDARD.encode(&data)});
    let sent = client.act_with(Method::POST, &path, json!({"Packages": [package], "AutoSaveContacts": 0})).await;
    report.answer("sending it", &sent, SENDING);
    Ok(())
}

async fn run(given: Zeroizing<String>) -> Result<usize, String> {
    let saved: Saved = serde_json::from_str(&given).map_err(|_| "LIVE_SESSION does not read")?;
    let service = Service::new(PROTON_API, Arc::new(Borrowed(given)), Box::new(|_| {})).map_err(at("starting"))?;
    service.forbid_token_refresh();
    if service.restore().await.map_err(at("opening the session"))? != AuthStep::Ready {
        return Err("the session is not usable without a renewal".into());
    }
    let client = Client::new(PROTON_API).map_err(at("starting"))?;
    client.forbid_refresh();
    client.set_session(Some(saved.session));
    let own = service.addresses().first().map(|one| one.email.clone()).ok_or("the account has no address")?;
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map_err(|_| "the clock is wrong")?.as_secs();
    let subject = format!("PM Light check {stamp}");

    let mut report = Report { failed: 0 };
    let (letter, id) = send_one(&service, &own, &subject).await?;
    let again = service.send_composed(&mut letter.clone(), choices()).await;
    report.check("the app knows at once that it went", matches!(again, Err(Error::AlreadySent)));
    report.check("exactly one letter arrived", arrived(&service, &subject).await? == 1);
    ask_again(&client, &id, &own, &mut report).await?;
    let again = service.save_draft(&mut letter.clone()).await;
    report.check("the app knows later that it went", matches!(again, Err(Error::AlreadySent)));

    // What "Discard" does in a window whose letter went without word of it.
    let discarded = service.delete_permanently(std::slice::from_ref(&id), "drafts").await;
    say(&format!("    throwing it away as a draft: {}", if discarded.is_ok() { "accepted" } else { "refused" }));
    let still = client.get::<Reply>(&format!("/mail/v4/messages/{id}")).await;
    report.check("the letter that went is still there", still.is_ok());
    report.check("exactly one letter is there at the end", arrived(&service, &subject).await? == 1);

    let to_trash = MessageChanges { folder: Some("trash".into()), ..Default::default() };
    report.check("the letter is in the trash now", service.patch(&[id], &to_trash).await.is_ok());
    Ok(report.failed)
}

fn main() -> ExitCode {
    let given = std::env::var("LIVE_SESSION").ok().filter(|value| !value.trim().is_empty()).map(Zeroizing::new);
    let Some(given) = given else {
        say("LIVE_SESSION is needed: this never borrows the app's own session");
        return ExitCode::FAILURE;
    };
    let runtime = match tokio::runtime::Builder::new_multi_thread().enable_all().build() {
        Ok(runtime) => runtime,
        Err(error) => {
            say(&format!("no runtime: {:?}", error.kind()));
            return ExitCode::FAILURE;
        }
    };
    match runtime.block_on(run(given)) {
        Ok(0) => ExitCode::SUCCESS,
        Ok(failed) => {
            say(&format!("{failed} checks failed"));
            ExitCode::FAILURE
        }
        Err(why) => {
            say(&format!("stopped: {why}"));
            ExitCode::FAILURE
        }
    }
}
