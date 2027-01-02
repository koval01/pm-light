//! A letter with everything in it, from an account to itself through the real Proton, and what arrives compared with
//! what was written: text, pictures, files, Cc and Bcc, and that a file taken out of the saved draft stays out.
//!
//! It runs only on the account named in `LIVE_ACCOUNT`, and writes to nobody else: with another session saved, or a
//! recipient that is not that account, it stops before anything is sent. The session is borrowed as in `live_check`,
//! and the output holds numbers and yes or no. `LIVE_ACCOUNT=... cargo run -p pm-light --example live_letter`

use keyring::Entry;
use pm_light_core::{
    AuthStep, PROTON_API, Service, SessionStore,
    compose::{self, ComposeState, SendOptions},
    crypto::SignatureStatus,
    model::{ListOptions, Message, OutgoingFile},
};
use std::io::Write as _;
use std::{
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const WAIT_ROUNDS: u32 = 20;
const WAIT_STEP: Duration = Duration::from_secs(30);
const PICTURE: &str =
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";
const MARKS: [&str; 6] = [
    "\u{41f}\u{440}\u{438}\u{432}\u{435}\u{442}, <b>\u{43c}\u{438}\u{440}</b>",
    "😀",
    "שלום مرحبا",
    "日本語",
    "<li>nested</li>",
    "1 &lt; 2",
];

/// A line of the report, to the terminal that runs this; a closed one is no reason to stop.
fn say(text: &str) {
    let _ = writeln!(std::io::stdout().lock(), "{text}");
}

/// Reads the saved session and can change nothing, so the app stays signed in.
struct Borrowed(Option<String>);

impl SessionStore for Borrowed {
    fn load(&self) -> Option<String> {
        self.0.clone()
    }
    fn save(&self, _: &str) {}
    fn clear(&self) {}
}

/// The account's own address with a word after a plus: Proton delivers it to the same mailbox.
fn tagged(account: &str, tag: &str) -> Result<String, String> {
    let (name, domain) = account.split_once('@').ok_or("LIVE_ACCOUNT is not an address")?;
    Ok(format!("{name}+{tag}@{domain}"))
}

struct Report {
    failed: usize,
}

impl Report {
    fn check(&mut self, what: &str, holds: bool) {
        self.failed += usize::from(!holds);
        say(&format!("{} {what}", if holds { "yes" } else { "NO " }));
    }
}

fn staged(service: &Service, name: &str, mime: &str, data: &[u8]) -> OutgoingFile {
    let staged_id = service.stage_file(data.to_vec());
    OutgoingFile { name: name.into(), mime: mime.into(), size: data.len() as u64, staged_id }
}

async fn arrival(service: &Service, subject: &str) -> Result<Option<Arc<Message>>, String> {
    for _ in 0..WAIT_ROUNDS {
        tokio::time::sleep(WAIT_STEP).await;
        for folder in ["inbox", "spam"] {
            let options = ListOptions { limit: Some(15), ..Default::default() };
            let list = service.list(folder, &options).await.map_err(|e| e.to_string())?;
            if let Some(meta) = list.into_iter().find(|m| m.subject == subject) {
                say(&format!("it arrived in {folder}"));
                return service.message(&meta.id).await.map(Some).map_err(|e| e.to_string());
            }
        }
    }
    Ok(None)
}

async fn run() -> Result<usize, String> {
    let account = std::env::var("LIVE_ACCOUNT").map_err(|_| "set LIVE_ACCOUNT".to_string())?;
    let entry = Entry::new("org.koval-dev.pm-light", "session").map_err(|e| e.to_string())?;
    let saved = entry.get_password().map_err(|e| format!("keychain: {e}"))?;
    let service =
        Service::new(PROTON_API, Arc::new(Borrowed(Some(saved))), Box::new(|_| {})).map_err(|e| e.to_string())?;
    service.forbid_token_refresh();
    if service.restore().await.map_err(|e| e.to_string())? != AuthStep::Ready {
        return Err("the saved session is not usable without a refresh".into());
    }
    if !service.addresses().iter().all(|own| own.email.eq_ignore_ascii_case(&account)) {
        let own = service.addresses();
        let named = own.iter().filter(|one| one.email.eq_ignore_ascii_case(&account)).count();
        return Err(format!("refusing: {named} of the session's {} addresses is LIVE_ACCOUNT", own.len()));
    }

    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map_err(|e| e.to_string())?.as_secs();
    let subject = format!("\u{41f}\u{440}\u{43e}\u{432}\u{435}\u{440}\u{43a}\u{430} «PM Light» 😀 & \"{stamp}\"");
    let body = format!(
        concat!(
            "<div style=\"font-family: Georgia, serif;\">\u{41f}\u{440}\u{438}\u{432}\u{435}\u{442}, <b>\u{43c}\u{438}\u{440}</b> &amp; <i>\u{434}\u{440}\u{443}\u{437}\u{44c}\u{44f}</i> 😀</div>",
            r"<ul><li>one<ol><li>nested</li></ol></li></ul>",
            r#"<table border="1"><tr><td>שלום مرحبا</td></tr><tr><td>日本語</td><td>1 &lt; 2</td></tr></table>"#,
            r#"<p><img alt="dot" src="data:image/png;base64,{}" width="40"></p>"#
        ),
        PICTURE
    );
    let large: Vec<u8> = (0..=255_u8).cycle().take(300_000).collect();
    let wanted: [(&str, &[u8]); 2] = [
        ("\u{414}\u{43e}\u{433}\u{43e}\u{432}\u{43e}\u{440} №5 (final).pdf", &large),
        ("notes.txt", b"line\r\nline\n"),
    ];
    let (cc, bcc) = (tagged(&account, "cc")?, tagged(&account, "bcc")?);
    let mut files: Vec<OutgoingFile> =
        wanted.iter().map(|(name, data)| staged(&service, name, "application/octet-stream", data)).collect();
    files.push(staged(&service, "taken-out.txt", "text/plain", b"this must not arrive"));
    let mut letter = ComposeState {
        from: Some(account.clone()),
        cc: cc.clone(),
        bcc: bcc.clone(),
        body,
        files,
        ..compose::compose_prepared(std::slice::from_ref(&account), &subject, "")
    };

    let mut report = Report { failed: 0 };
    let draft = service.save_draft(&mut letter).await.map_err(|e| format!("saving the draft: {e}"))?;
    report.check("the draft holds three files", draft.attachments.len() == 3);
    let existing = draft.attachments.into_iter().filter(|file| file.name != "taken-out.txt").collect();
    let mut letter = ComposeState { draft_id: Some(draft.id), existing, files: Vec::new(), ..letter };
    let options = SendOptions { auto_save_contacts: Some(false), ..Default::default() };
    service.send_composed(&mut letter, options).await.map_err(|e| format!("sending: {e}"))?;
    say("sent");

    let Some(message) = arrival(&service, &subject).await? else { return Err("it did not arrive in time".into()) };
    report.check("the signature is valid", message.signature == SignatureStatus::Valid);
    for (number, mark) in MARKS.iter().enumerate() {
        report.check(&format!("the text keeps part {}", number + 1), message.body.contains(mark));
    }
    report.check("the picture is shown in the text", message.safe_body.contains(PICTURE));
    report.check("the text points at the picture by cid", message.body.contains("src=\"cid:"));
    report.check("Cc names the copy", message.cc.iter().any(|one| one.email == cc));
    let named = |list: &[pm_light_core::model::Address]| list.iter().any(|one| one.email == bcc);
    report.check("To and Cc do not name Bcc", !named(&message.cc) && !named(&message.meta.to));
    let listed: Vec<_> = message.attachments.iter().filter(|file| !file.inline).collect();
    report.check("the file taken out did not arrive", !listed.iter().any(|file| file.name == "taken-out.txt"));
    report.check("exactly the two files are listed", listed.len() == wanted.len());
    for (name, data) in wanted {
        let Some(file) = listed.iter().find(|file| file.name == name) else {
            report.check("a file kept its name", false);
            continue;
        };
        let opened =
            service.attachment(&message.meta.id, file, &message.address_id).await.map_err(|e| e.to_string())?;
        report.check("a file arrived byte for byte", opened == data);
    }
    Ok(report.failed)
}

fn main() {
    let runtime = match tokio::runtime::Builder::new_multi_thread().enable_all().build() {
        Ok(runtime) => runtime,
        Err(error) => return say(&format!("stopped: {error}")),
    };
    match runtime.block_on(run()) {
        Ok(0) => say("the letter arrived as written"),
        Ok(failed) => say(&format!("{failed} checks failed")),
        Err(error) => say(&format!("stopped: {error}")),
    }
}
