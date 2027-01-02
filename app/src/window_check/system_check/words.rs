//! What the system check can be asked for. Each word is one of this file's own, with at most one number or word after it.

use super::{ANSWERED, CHOSEN, SIZE};
use crate::{
    App, accounts, actions, counts, dns_window, journal_window, mail_view, page_view, preview, print_view, tray,
};
use crate::{mail_picture, moment_picker, notifications, preferences, print_dialog, startup};
use pm_light_core::{
    model::{Count, Counts, NewMail},
    print::sample_document,
};
use slint::{ComponentHandle, winit_030::WinitWindowAccessor};

/// Lines of the made-up mail: enough to scroll.
const LINES: usize = 60;

/// True when the word is known.
pub fn run(app: &App, asked: &str) -> bool {
    let (word, more) = asked.split_once(' ').unwrap_or((asked, ""));
    let on = more == "on";
    let window = app.window();
    match word {
        "state" => {}
        "mailbox" => mailbox(app),
        "mail" => mail(app, more),
        "no-mail" => close_mail(app),
        "unread" => unread(app, more.parse().unwrap_or(0)),
        "choose" => choose(app),
        "question" => {
            let yes = actions::confirmed("TEST BUILD", "A question of the system check.", "Yes", more);
            ANSWERED.set(if yes { "yes" } else { "no" });
        }
        "file" => {
            let picked = actions::file_dialog().and_then(|dialog| dialog.set_title("TEST BUILD").pick_file());
            ANSWERED.set(if picked.is_some() { "a file" } else { "no file" });
        }
        "notify" => notify(app, more.parse().unwrap_or(1)),
        "print" => print(app),
        "journal" => journal_window::open(),
        "dns" => dns_window::open(),
        "write" => write(),
        "put-away" => crate::composer::abandon(),
        "check" => check(app),
        "sizes" => sizes(app),
        "place" => mail_view::place(app),
        "text" => preview::show_text(app, "TEST BUILD.txt", b"A line of text.\n".repeat(200)),
        "moment" => moment(app),
        "shut" => {
            journal_window::close();
            dns_window::close();
            preview::close();
            moment_picker::close();
        }
        "minimise" => window.set_minimized(on),
        "maximise" => window.set_maximized(on),
        "full-screen" => window.set_fullscreen(on),
        "login" => {
            let taken = startup::set(on);
            log::info!("the system check: starting with the system was {}", if taken { "set" } else { "refused" });
        }
        "tray" => {
            preferences::change(|chosen| {
                chosen.menu_bar_icon = on;
                chosen.close_to_tray = on;
            });
            tray::install(app);
        }
        _ => return false,
    }
    true
}

pub(super) fn mailbox(app: &App) {
    app.set_asking_tor(false);
    app.set_ready(true);
    app.set_loading(false);
    app.set_folder_title("TEST BUILD".into());
    app.window().set_size(SIZE);
    // Whatever else the machine opened must not stand in front of the pictures.
    app.window().with_winit_window(slint::winit_030::winit::window::Window::focus_window);
}

/// A made-up mail, drawn by `engine`: 0 the system's web view, 1 Blitz.
fn mail(app: &App, engine: &str) {
    preferences::change(|chosen| chosen.mail_engine = u8::from(engine != "0"));
    app.set_has_mail(true);
    app.set_opening(false);
    app.set_plain(false);
    app.set_subject("TEST BUILD: a made-up mail".into());
    app.set_sender("Ann Example".into());
    app.set_address("ann@example.com".into());
    app.set_date("29.12.2026 11:03".into());
    let html = "<p>A line of a made-up mail, long enough to fill the page.</p>".repeat(LINES);
    mail_view::show_finished(app, &html);
}

fn write() {
    use pm_light_core::compose::{ComposeMode, ComposeState};
    let Some(service) = accounts::current() else { return };
    let state = ComposeState {
        mode: ComposeMode::New,
        draft_id: None,
        from: None,
        to: String::new(),
        cc: String::new(),
        bcc: String::new(),
        subject: "TEST BUILD".into(),
        body: "<p>A line of a made-up letter.</p>".repeat(30),
        parent_id: None,
        action: None,
        existing: Vec::new(),
        files: Vec::new(),
        plain: false,
    };
    crate::composer::start_prepared(&service, state);
}

fn check(app: &App) {
    app.set_ready(false);
    app.global::<crate::Auth>().set_step(6);
    let weak = app.as_weak();
    slint::Timer::single_shot(std::time::Duration::from_millis(600), move || {
        let Some(app) = weak.upgrade() else { return };
        let Some(page) = crate::verify::page_url("https://verify.proton.me/", "en", false) else { return };
        log::info!("trial: the check opened: {}", crate::verify::open(&app, &page, |_| ()));
    });
}

fn sizes(_app: &App) {
    #[cfg(target_os = "linux")]
    mail_view::with_page(|view| {
        use gtk::prelude::WidgetExt as _;
        use wry::WebViewExtUnix as _;
        let page = view.webview();
        let of = |window: Option<gtk::gdk::Window>| window.map(|window| (window.width(), window.height()));
        log::info!(
            "trial: GTK's window and page {:?}, their places on the display {:?} {:?}, scale {}",
            crate::webviews::laid_out(view),
            of(page.toplevel().and_then(|top| top.window())),
            of(page.window()),
            page.scale_factor()
        );
    });
}

fn close_mail(app: &App) {
    mail_view::close();
    page_view::close();
    app.set_has_mail(false);
}

/// As an answer of Proton's brings it, by the one way the count takes onto the icons.
fn unread(app: &App, unread: u64) {
    counts::show(app, &Counts::from([("inbox".to_string(), Count { total: unread, unread })]));
}

/// Three things to choose from, at the pointer, in the system's own menu.
fn choose(app: &App) {
    CHOSEN.set(0);
    let options = ["First", "Second", "Third"].map(str::to_string);
    tray::choose(app, &options, |_, position| CHOSEN.set(position.saturating_add(1)));
}

/// As for new mail in an account that is not on screen, without asking Proton from whom it came.
fn notify(app: &App, count: u64) {
    preferences::change(|chosen| {
        chosen.notifications = true;
        chosen.notification_details = false;
    });
    let Some(service) = accounts::current() else { return };
    let whose = notifications::Whose { slot: String::new(), email: String::new() };
    notifications::announce_beside(app, service, NewMail { count, since: 0 }, whose);
}

fn print(app: &App) {
    let options = mail_picture::options(true);
    print_view::print(app, sample_document(&options, &print_dialog::labels(app)), &options);
}

fn moment(app: &App) {
    let request = moment_picker::Request {
        heading: "TEST BUILD".to_string(),
        value: String::new(),
        with_time: true,
        earliest: None,
        check: None,
    };
    moment_picker::open(app, &request, |_| {});
}
