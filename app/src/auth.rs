//! Getting into the account: the saved session, the sign-in steps, the app password, and what
//! happens when a session ends. Rules from `docs/DEVELOPMENT.md` hold here: a failed sign-in is never tried
//! again by itself, and the words Proton answered with go to the person, never to a log.

mod silence;
mod verification;

use crate::{
    App, Auth, accounts, actions, composer, counts, guard, incoming, keyboard, preview, session, settings, sync,
    verify, view,
};
use pm_light_core::{
    AuthStep, Service,
    accounts::Accounts,
    client::Ending,
    error::{Error, Link},
};
use slint::{ComponentHandle, ModelRc, SharedString, Timer, VecModel, Weak};
use std::{future::Future, rc::Rc, sync::Arc, time::Duration};
use zeroize::Zeroizing;

const STEP_NONE: i32 = 0;
const STEP_CREDENTIALS: i32 = 1;
const STEP_CODE: i32 = 2;
const STEP_MAILBOX: i32 = 3;
const STEP_LOCKED: i32 = 4;
const STEP_WAITING: i32 = 5;
const STEP_VERIFY: i32 = 6;
const CODE_LENGTH: usize = 6;
const LAID_OUT: Duration = Duration::from_millis(50);
pub const FIRST_FOLDER: &str = "inbox";

const ERROR_INTERNAL: i32 = 1;
const ERROR_UNTRUSTED: i32 = 2;
const ERROR_NETWORK: i32 = 3;
const ERROR_WRONG_PASSWORD: i32 = 4;
const ERROR_UNAVAILABLE: i32 = 5;
const ERROR_SAID: i32 = 6;
const ERROR_NO_DNS: i32 = 7;
const ERROR_NO_TOR: i32 = 8;

/// What to say about a failure, as `describeError` does in `main`: a code for words the window
/// knows, or the server's own words, which explain more than a status.
fn error_of(error: &Error) -> (i32, String) {
    match error {
        Error::Cancelled | Error::TooManyAttempts { .. } | Error::SessionEnded => (0, String::new()),
        Error::Untrusted => (ERROR_UNTRUSTED, String::new()),
        Error::Network(_) => (ERROR_NETWORK, String::new()),
        Error::WrongPassword => (ERROR_WRONG_PASSWORD, String::new()),
        Error::Api { status, code, message } if *code != 0 || !message.is_empty() => {
            (ERROR_SAID, format!("{message} (code {code}, HTTP {status})"))
        }
        Error::Api { .. } if error.link() == Some(Link::Unavailable) => (ERROR_UNAVAILABLE, String::new()),
        Error::Other(message) | Error::Crypto(message) => (ERROR_SAID, message.clone()),
        _ => (ERROR_INTERNAL, String::new()),
    }
}

/// The cells of a two-factor code: the window cannot cut a string itself.
fn show_code(auth: &Auth<'_>, code: &str) {
    if auth.get_code() != code {
        auth.set_code(code.into());
    }
    let cells: Vec<SharedString> = code.chars().map(|digit| digit.to_string().into()).collect();
    auth.set_code_cells(ModelRc::from(Rc::new(VecModel::from(cells))));
}

/// Whether the journal may be opened on a screen: not over the lock, nor over Proton's page, whose webview covers it.
pub const fn offers_journal(step: i32) -> bool {
    matches!(step, STEP_NONE | STEP_CREDENTIALS | STEP_CODE | STEP_MAILBOX | STEP_WAITING)
}

fn clear_fields(auth: &Auth<'_>) {
    auth.set_password(SharedString::new());
    show_code(auth, "");
    auth.set_recovery(SharedString::new());
    auth.set_mailbox(SharedString::new());
    auth.set_lock_password(SharedString::new());
}

fn show_step(app: &App, step: i32) {
    let auth = app.global::<Auth>();
    if step != STEP_VERIFY {
        verify::close();
    }
    auth.set_error(0);
    auth.set_error_text(SharedString::new());
    auth.set_busy(false);
    clear_fields(&auth);
    if !offers_journal(step) && step != STEP_NONE {
        crate::journal_window::close();
        crate::dns_window::close();
    }
    auth.set_dns_name(crate::dns_window::name(app).into());
    auth.set_another_account(accounts::another());
    auth.set_step(step);
    view::reveal(app);
}

/// `silent` says who did not answer, when that is what failed.
fn show_error(app: &App, error: &Error, silent: Option<i32>) {
    let (code, text) = silent.map_or_else(|| error_of(error), |code| (code, String::new()));
    let auth = app.global::<Auth>();
    auth.set_busy(false);
    auth.set_error(code);
    auth.set_error_text(text.into());
    if let Error::TooManyAttempts { seconds } = error {
        auth.set_frozen(i32::try_from(*seconds).unwrap_or(i32::MAX));
    }
    show_code(&auth, "");
}

/// Runs one step, and takes the next from its answer. A failure stays on the screen it came from.
fn act(
    service: &Arc<Service>,
    app: &App,
    step: impl Future<Output = pm_light_core::error::Result<AuthStep>> + Send + 'static,
) {
    let auth = app.global::<Auth>();
    auth.set_busy(true);
    auth.set_error(0);
    auth.set_error_text(SharedString::new());
    let (service, weak) = (service.clone(), app.as_weak());
    tokio::spawn(async move {
        let answer = step.await;
        let silent = who_was_silent(&service, &answer).await;
        go_on(&service, &weak, answer, silent);
    });
}

async fn who_was_silent(service: &Service, answer: &pm_light_core::error::Result<AuthStep>) -> Option<i32> {
    match answer {
        Ok(_) => None,
        Err(error) => silence::behind(service, error).await,
    }
}

fn go_on(
    service: &Arc<Service>,
    weak: &Weak<App>,
    answer: pm_light_core::error::Result<AuthStep>,
    silent: Option<i32>,
) {
    let (service, again) = (service.clone(), weak.clone());
    let _ = weak.upgrade_in_event_loop(move |app| match answer {
        _ if !accounts::on_screen(&service) => log::info!("an account answered after another took the window"),
        Ok(step) => apply(&service, &app, &again, step),
        Err(error) => show_error(&app, &error, silent),
    });
}

fn apply(service: &Arc<Service>, app: &App, weak: &Weak<App>, step: AuthStep) {
    match step {
        AuthStep::Ready => {
            show_step(app, STEP_NONE);
            crate::account_panel::dress(service, app);
            crate::tour::offer(app);
            crate::list_style::offer(app);
            crate::private_details::offer(app);
            app.global::<Auth>().set_session_ended(false);
            accounts::opened(weak.clone());
            open_mailbox(service, weak);
            guard::say_if_restarted(app);
        }
        AuthStep::Credentials => show_step(app, STEP_CREDENTIALS),
        AuthStep::Totp => show_step(app, STEP_CODE),
        AuthStep::Mailbox => show_step(app, STEP_MAILBOX),
        AuthStep::Locked => show_locked(service, app),
        AuthStep::Waiting { link } => wait_for(service, app, weak, link),
        AuthStep::Verify { challenge } => verification::show(service, app, weak, &challenge.web_url),
    }
}

/// Nothing of a mailbox stays on screen: it was locked, its session ended, or another account takes its place.
pub fn clear_mailbox(app: &App) {
    // First: it may lie over a window that goes next.
    crate::popup::close();
    crate::journal_window::close();
    crate::dns_window::close();
    incoming::mailbox_closed();
    preview::close();
    composer::abandon();
    settings::abandon(app);
    view::forget_mailbox(app);
    counts::forget(app);
}

/// The app locked itself, and stays so until it is opened again.
pub fn locked(accounts: &Accounts, app: &App) {
    clear_mailbox(app);
    // Locked while an account was being added, the one before it is back.
    accounts::switching::follow(&accounts.open(), app);
    show_locked(&accounts.open(), app);
}

/// Before an account's first screen: none of the one before it.
pub fn begin_again(app: &App) {
    let auth = app.global::<Auth>();
    auth.set_username(SharedString::new());
    auth.set_session_ended(false);
    app.set_loading(true);
    show_step(app, STEP_NONE);
}

fn show_locked(service: &Arc<Service>, app: &App) {
    show_step(app, STEP_LOCKED);
    let auth = app.global::<Auth>();
    auth.set_touch_id(session::touch_id::available() && session::has_unlock_key());
    auth.set_frozen(i32::try_from(service.unlock_wait()).unwrap_or(i32::MAX));
}

/// Keeps trying by itself, as often as the kind of trouble deserves. The screen offers the way out.
fn wait_for(service: &Arc<Service>, app: &App, weak: &Weak<App>, link: Link) {
    show_step(app, STEP_WAITING);
    app.global::<Auth>().set_waiting_for(match link {
        Link::Unavailable => 1,
        Link::Untrusted => 2,
        _ => 0,
    });
    app.global::<Auth>().set_through_tor(service.through_tor());
    let (service, weak) = (service.clone(), weak.clone());
    Timer::single_shot(link.retry_delay(), move || {
        let waiting = weak.upgrade().is_some_and(|app| app.global::<Auth>().get_step() == STEP_WAITING);
        if waiting && accounts::on_screen(&service) {
            try_again(&service, &weak);
        }
    });
}

/// Asks Proton again for the saved session. The saved session is never given up here: being offline is no reason
/// to sign in again.
fn try_again(service: &Arc<Service>, weak: &Weak<App>) {
    let (service, weak) = (service.clone(), weak.clone());
    tokio::spawn(async move {
        let step = service.reopen().await;
        go_on(&service, &weak, Ok(step), None);
    });
}

/// The session is open: from here on this is the mailbox.
fn open_mailbox(service: &Arc<Service>, app: &Weak<App>) {
    let (service, app) = (service.clone(), app.clone());
    incoming::mailbox_open();
    keyboard::read_settings(&service, &app);
    tokio::spawn(async move {
        // A row is written once, so what the account chose for it has to be known first.
        // First: whether mail stands in conversations, and whether the inbox is shown by category, decide which counts
        // are asked for.
        futures::join!(service.read_habits(), service.read_categories());
        let answers = futures::join!(service.folders(), service.counts(), service.time_settings());
        if !accounts::on_screen(&service) {
            return;
        }
        let folder_count = if let (Ok(folders), Ok(counts), _) = answers {
            sync::mailbox_read(&app);
            view::folder_rows(&app, &folders, &counts, FIRST_FOLDER);
            folders.len()
        } else {
            view::failed(&app);
            let _ = app.upgrade_in_event_loop(|_| sync::request_check());
            0
        };
        view::loading_mail(&app);
        service.view_begin_paged(crate::list_style::paged());
        service.view_open(FIRST_FOLDER).await;
        crate::account_check::mailbox_opened(&service, &app, folder_count);
    });
}

/// The sidebar again, after folders or labels changed.
pub fn refresh_folders(service: &Arc<Service>, app: &Weak<App>) {
    refresh_folders_after(service, app, |_| {});
}

/// The folder open now stays the one lit, and `then` runs once the sidebar has been redrawn.
pub fn refresh_folders_after(service: &Arc<Service>, app: &Weak<App>, then: impl FnOnce(&App) + Send + 'static) {
    let (service, weak) = (service.clone(), app.clone());
    let active =
        crate::actions::main_window().map_or_else(|| FIRST_FOLDER.to_string(), |app| app.get_folder_id().to_string());
    tokio::spawn(async move {
        if let (Ok(folders), Ok(counts)) = (service.folders().await, service.counts().await)
            && accounts::on_screen(&service)
        {
            view::folder_rows(&weak, &folders, &counts, &active);
        }
        let _ = weak.upgrade_in_event_loop(move |app| then(&app));
    });
}

pub fn start(service: &Arc<Service>, app: &Weak<App>) {
    let (service, weak) = (service.clone(), app.clone());
    tokio::spawn(async move {
        let step = service.reopen().await;
        go_on(&service, &weak, Ok(step), None);
    });
}

/// However the session ended, nothing of the account stays on screen. The key Touch ID gives opens every account, and
/// goes with the `last` of them.
pub fn session_ended(app: &App, ending: Ending, last: bool) {
    clear_mailbox(app);
    if last {
        session::forget_unlock_key();
    }
    show_step(app, STEP_CREDENTIALS);
    app.global::<Auth>().set_session_ended(ending == Ending::Refused);
    crate::bring_back::show(app);
}

pub fn ask_to_sign_out(service: &Arc<Service>, app: &App) {
    if actions::ask_to_sign_out(app) {
        let service = service.clone();
        tokio::spawn(async move {
            if let Err(error) = service.sign_out().await {
                log::warn!("signing out on Proton's side failed: {}", error.kind());
            }
        });
    }
}

/// Several accounts at once. The one on screen goes last, so that none of the others takes its place for a moment.
pub fn sign_out_of(accounts: &'static Accounts, slots: Vec<String>) {
    let leaving = accounts.all().into_iter().rev().filter(move |(slot, _)| slots.contains(slot));
    let services: Vec<Arc<Service>> = leaving.map(|(_, service)| service).collect();
    log::info!("signing out of {} accounts", services.len());
    tokio::spawn(async move {
        for service in services {
            if let Err(error) = service.sign_out().await {
                log::warn!("signing out on Proton's side failed: {}", error.kind());
            }
        }
    });
}

fn digits_of(text: &str) -> String {
    text.chars().filter(char::is_ascii_digit).take(CODE_LENGTH).collect()
}

pub fn connect(accounts: &'static Accounts, app: &App) {
    let auth = app.global::<Auth>();
    let weak = app.as_weak();
    auth.on_sign_in(move || {
        let Some(app) = weak.upgrade() else { return };
        let auth = app.global::<Auth>();
        let username = auth.get_username().to_string();
        let password = Zeroizing::new(auth.get_password().to_string());
        let service = accounts.open();
        act(&accounts.open(), &app, async move { service.sign_in(&username, &password).await });
    });
    let weak = app.as_weak();
    let submit_code = move |code: String| {
        let Some(app) = weak.upgrade() else { return };
        let service = accounts.open();
        act(&accounts.open(), &app, async move { service.submit_totp(&code).await });
    };
    let submit = submit_code.clone();
    let weak = app.as_weak();
    auth.on_code_edited(move || {
        let Some(app) = weak.upgrade() else { return };
        let auth = app.global::<Auth>();
        let code = digits_of(&auth.get_code());
        show_code(&auth, &code);
        // A code works once, so a failed one is cleared rather than left to be sent again.
        if code.len() == CODE_LENGTH && !auth.get_busy() {
            submit(code);
        }
    });
    auth.on_recovery_sent(move |code| submit_code(code.trim().to_string()));
    let weak = app.as_weak();
    auth.on_mailbox_sent(move || {
        let Some(app) = weak.upgrade() else { return };
        let auth = app.global::<Auth>();
        let password = Zeroizing::new(auth.get_mailbox().to_string());
        let service = accounts.open();
        act(&accounts.open(), &app, async move { service.submit_mailbox_password(&password).await });
    });
    let weak = app.as_weak();
    auth.on_unlock(move || {
        let Some(app) = weak.upgrade() else { return };
        let auth = app.global::<Auth>();
        let password = Zeroizing::new(auth.get_lock_password().to_string());
        let service = accounts.open();
        act(&accounts.open(), &app, async move { service.unlock_app(&password).await });
    });
    let weak = app.as_weak();
    auth.on_touch_unlock(move || {
        let Some(app) = weak.upgrade() else { return };
        let reason = app.global::<Auth>().get_touch_reason().to_string();
        let service = accounts.open();
        act(&accounts.open(), &app, async move {
            let confirmed = tokio::task::spawn_blocking(move || session::touch_id::confirm(&reason)).await;
            if !confirmed.unwrap_or(false) {
                return Err(Error::Cancelled);
            }
            let key = session::unlock_key().ok_or(Error::WrongPassword)?;
            service.unlock_with_key(key).await
        });
    });
    let weak = app.as_weak();
    auth.on_other_account(move || {
        if let Some(app) = weak.upgrade() {
            accounts::switching::back(accounts, &app);
        }
    });
    let weak = app.as_weak();
    auth.on_forgot(move || {
        let Some(app) = weak.upgrade() else { return };
        if actions::ask_to_forget(&app) {
            accounts.forget_all();
        }
    });
    let weak = app.as_weak();
    auth.on_leave_tor(move || {
        let Some(app) = weak.upgrade() else { return };
        if actions::ask_to_leave_tor(&app) {
            log::info!("Tor left from the waiting screen");
            crate::tor_link::leave();
        }
    });
    verification::connect(accounts, app);
    auth.on_repository_requested(|| crate::outside::open_link(pm_light_core::REPOSITORY));
    auth.on_releases_requested(|| crate::outside::open_link(&format!("{}/releases", pm_light_core::REPOSITORY)));
    crate::account_panel::connect(accounts, app);
}

#[cfg(test)]
mod tests;
