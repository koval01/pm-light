//! The mail as the site shows it: the inbox, a mail and its conversation, the same in dark, the account, the lock, and
//! the windows of their own for writing, searching and choosing a DNS server.

use super::sample::Sample;
use crate::ui::{
    AccountCard, App, Auth, BodyLine, Chip, ChipLine, ChipLines, ComposeWindow, DnsWindow, FolderRow, MailRow,
    SearchBuilder, Theme, ThreadRow,
};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::rc::Rc;

pub fn model<T: Clone + 'static>(items: Vec<T>) -> ModelRc<T> {
    ModelRc::from(Rc::new(VecModel::from(items)))
}

const BLUE: slint::Color = slint::Color::from_rgb_u8(0x3b, 0x6e, 0xd6);

/// The folders of an account, named by the window in its own language, and two of the person's own.
fn folders(sample: &Sample) -> ModelRc<FolderRow> {
    let system = ["inbox", "starred", "drafts", "scheduled", "snoozed", "sent", "archive", "spam", "trash", "all"];
    let mut rows: Vec<FolderRow> = system
        .iter()
        .map(|id| FolderRow {
            id: (*id).into(),
            unread: if *id == "inbox" || *id == "all" { 2 } else { 0 },
            active: *id == "inbox",
            ..FolderRow::default()
        })
        .collect();
    let own = |id: &str, name: &str, section: i32, dot: slint::Color| FolderRow {
        id: id.into(),
        name: name.into(),
        section,
        custom: true,
        dot,
        ..FolderRow::default()
    };
    rows.push(FolderRow { unread: 1, ..own("work", &sample.work, 1, slint::Color::default()) });
    rows.push(own("travel", &sample.travel, 2, slint::Color::from_rgb_u8(0x2f, 0x7d, 0x5b)));
    model(rows)
}

fn rows(sample: &Sample) -> ModelRc<MailRow> {
    let groups = [1, 0, 3, 0, 0];
    let rows =
        sample.rows.iter().zip(groups).zip(["a", "b", "c", "d", "e"]).map(|(((sender, subject, date), group), id)| {
            MailRow {
                id: id.into(),
                sender: sender.into(),
                subject: subject.into(),
                date: date.into(),
                group,
                initials: sender.chars().take(1).collect::<String>().into(),
                tint: BLUE,
                age: group.max(1),
                unread: id == "a" || id == "d",
                starred: id == "d",
                selected: id == "a",
                has_files: id == "b",
                thread: if id == "c" { 3 } else { 0 },
                expires: match id {
                    "c" => 0,
                    "d" => 12,
                    _ => -1,
                },
                ..MailRow::default()
            }
        });
    model(rows.collect())
}

fn mailbox(app: &App, sample: &Sample) {
    app.set_ready(true);
    app.set_loading(false);
    app.set_stage(2);
    app.set_folders(folders(sample));
    app.set_rows(rows(sample));
    app.set_folder_id("inbox".into());
    app.set_inbox_unread(2);
    app.set_folder_unread(2);
    app.set_updated("11:05".into());
    app.set_tor_state(2);
    app.set_tor_text("Tor · DE → NL → CH".into());
    app.set_account_initials("AE".into());
    app.set_has_mail(false);
}

fn open_mail(app: &App, sample: &Sample) {
    let (sender, subject, _) = &sample.rows[0];
    app.set_has_mail(true);
    app.set_opening(false);
    app.set_plain(true);
    app.set_subject(subject.into());
    app.set_sender(sender.into());
    app.set_address("ann@example.com".into());
    app.set_sender_initials("AE".into());
    app.set_sender_tint(BLUE);
    app.set_date(sample.date.as_str().into());
    app.set_expires_at(sample.expires.as_str().into());
    let lines = sample.lines.iter().map(|text| BodyLine { text: text.into(), ..BodyLine::default() });
    app.set_lines(model(lines.collect()));
}

/// Pictures of the main window, each passed to `shoot` by its name.
pub fn main_window(app: &App, sample: &Sample, shoot: &mut impl FnMut(&str)) {
    mailbox(app, sample);
    shoot("inbox");
    open_mail(app, sample);
    shoot("reading");

    let thread = sample.thread.iter().enumerate().map(|(index, (sender, date))| ThreadRow {
        id: index.to_string().into(),
        sender: sender.into(),
        date: date.into(),
        current: index == 2,
    });
    app.set_thread(model(thread.collect()));
    app.set_thread_open(true);
    shoot("conversation");
    app.set_thread(model(Vec::new()));
    app.set_thread_open(false);

    app.global::<Theme>().set_choice(2);
    shoot("dark");
    app.global::<Theme>().set_choice(1);

    app.set_account_card(AccountCard {
        name: sample.rows[0].0.as_str().into(),
        email: "ann@example.com".into(),
        initials: "AE".into(),
        plan: app.global::<crate::ui::Say>().invoke_text("account.planFree".into()),
        storage: sample.storage.as_str().into(),
        share: 0.2,
        loaded: true,
        can_lock: true,
        ..AccountCard::default()
    });
    app.set_account_open(true);
    shoot("account");
    app.set_account_open(false);

    let auth = app.global::<Auth>();
    auth.set_step(4);
    auth.set_lock_password("example".into());
    shoot("lock");
    auth.set_lock_password(SharedString::default());
    auth.set_step(0);
}

fn chips(names: &[String]) -> ChipLines {
    let chips = names.iter().zip(0..).map(|(name, index)| Chip { text: name.into(), index, bad: false });
    ChipLines { lines: model(vec![ChipLine { chips: model(chips.collect()) }]), last: model(Vec::new()) }
}

/// The windows of their own: writing a mail, building a search and choosing a DNS server, each at its usual size.
pub fn other_windows(sample: &Sample, font: &SharedString, shoot: &mut impl FnMut(&str, (u32, u32))) {
    let compose = ComposeWindow::new().expect("the new message");
    compose.global::<Theme>().set_other_font(font.clone());
    compose.set_from("ann@example.com".into());
    compose.set_to_people(chips(&sample.to));
    compose.set_subject(sample.subject.as_str().into());
    compose.set_expires(3);
    compose.set_panel(1);
    compose.show().expect("shown");
    shoot("writing", (760, 560));
    compose.hide().expect("hidden");

    let search = SearchBuilder::new().expect("the search");
    search.global::<Theme>().set_other_font(font.clone());
    let (words, from, after) = &sample.search;
    search.set_words(words.into());
    search.set_from(from.into());
    search.set_after(after.into());
    search.set_has_attachment(true);
    let form = pm_light_core::search::Form {
        words: words.clone(),
        from: from.clone(),
        after: after.clone(),
        has_attachment: true,
        ..pm_light_core::search::Form::default()
    };
    search.set_preview(form.text().into());
    search.show().expect("shown");
    shoot("search", (520, 560));
    search.hide().expect("hidden");

    let dns = DnsWindow::new().expect("the DNS choice");
    dns.global::<Theme>().set_other_font(font.clone());
    dns.show().expect("shown");
    shoot("dns", (540, 710));
    dns.hide().expect("hidden");
}
