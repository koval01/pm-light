//! The tray icon and the menus that open from the window. On macOS and Windows those menus are
//! the system's own; on Linux, where a system menu needs a GTK window, `popup.rs` opens a small
//! window of the app's own from the same list of entries.

use crate::{App, actions, mail_picture, menu, palette, popup::Entry, print_dialog, view};
use image::ImageFormat;
use proton_core::timing::SnoozeChoice;
use slint::{ComponentHandle, Weak};
use std::cell::RefCell;
#[cfg(any(target_os = "macos", target_os = "windows"))]
use tray_icon::menu::{CheckMenuItem, ContextMenu};
use tray_icon::{
    Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
    menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem},
};
#[cfg(any(target_os = "macos", target_os = "windows"))]
use wry::raw_window_handle::{HasWindowHandle, RawWindowHandle};

/// Single-colour on macOS, so that the system can tint it for a light or dark menu bar.
const ICON: &[u8] =
    if cfg!(target_os = "macos") { include_bytes!("../icons/tray.png") } else { include_bytes!("../icons/32x32.png") };
const OPEN: &str = "open";
const QUIT: &str = "quit";
const NAME: &str = "PM Light";
/// Enough for a menu bar. Anything longer means "a lot".
const MAX_SHOWN: u64 = 999;
const DETAILS: &str = "details";
const PROTECTION: &str = "protection";
const HEADERS: &str = "headers";
const PRINT: &str = "print";
const BLOCK: &str = "block";
const MOVE: &str = "move:";
const LABEL: &str = "label:";
const FROM: &str = "from:";
const SOURCE: &str = "source";
const SAVE_EML: &str = "save-eml";
const COPY_PICTURE: &str = "copy-picture";
const SHARE: &str = "share";
const CHOICE: &str = "choice:";
const LATER: &str = "snooze-later";
const TOMORROW: &str = "snooze-tomorrow";
const NEXT_WEEK: &str = "snooze-next-week";

type Chosen = Box<dyn FnOnce(&App, usize)>;

thread_local! {
    static CHOOSING: RefCell<Option<Chosen>> = const { RefCell::new(None) };
    static TRAY: RefCell<Option<TrayIcon>> = const { RefCell::new(None) };
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    static MORE: RefCell<Option<Menu>> = const { RefCell::new(None) };
    #[cfg(target_os = "macos")]
    static BAR: RefCell<Option<Menu>> = const { RefCell::new(None) };
}

fn icon() -> Option<Icon> {
    let picture = image::load_from_memory_with_format(ICON, ImageFormat::Png).ok()?.to_rgba8();
    let (width, height) = picture.dimensions();
    Icon::from_rgba(picture.into_raw(), width, height).ok()
}

fn item(id: &'static str, text: &str) -> MenuItem {
    MenuItem::with_id(id, text, true, None)
}

fn handle(app: &App, id: &str) {
    match id {
        OPEN => crate::bring_back::bring_back(app),
        menu::COMPOSE => app.invoke_compose("new".into()),
        menu::SYNC => app.invoke_reload(),
        menu::PALETTE => {
            if let Some(service) = actions::service() {
                palette::open(&service, app);
            }
        }
        QUIT => {
            if !crate::checks::refuses("quitting") {
                drop(slint::quit_event_loop());
            }
        }
        DETAILS => view::open_info(1),
        PROTECTION => view::open_info(2),
        HEADERS => view::open_info(3),
        SOURCE => view::open_info(4),
        SAVE_EML => actions::save_eml(),
        PRINT => {
            if let Some(service) = actions::service() {
                print_dialog::open(&service, app);
            }
        }
        BLOCK => actions::block_sender(),
        COPY_PICTURE | SHARE => {
            if let Some(service) = actions::service() {
                let purpose = if id == SHARE { mail_picture::Purpose::Share } else { mail_picture::Purpose::Copy };
                mail_picture::take(&service, app, purpose);
            }
        }
        LATER => actions::snooze(SnoozeChoice::Later),
        TOMORROW => actions::snooze(SnoozeChoice::Tomorrow),
        NEXT_WEEK => actions::snooze(SnoozeChoice::NextWeek),
        _ => {
            #[cfg(target_os = "macos")]
            if let Some(action) = id.strip_prefix(menu::EDIT) {
                view::with_front_window(app, |window| menu::edit(window, action));
                return;
            }
            if let Some(position) = id.strip_prefix(CHOICE).and_then(|position| position.parse().ok()) {
                if let Some(chosen) = CHOOSING.take() {
                    chosen(app, position);
                }
            } else if let Some(email) = id.strip_prefix(FROM) {
                actions::choose_sender(email);
            } else if let Some(target) = id.strip_prefix(MOVE) {
                actions::move_to(target.to_string());
            } else if let Some(label) = id.strip_prefix(LABEL) {
                let on = !view::current_labels().iter().any(|known| known == label);
                actions::set_label(label.to_string(), on);
            }
        }
    }
}

/// The menu bar lives as long as the app, and a dropped menu is gone from the screen too.
#[cfg(target_os = "macos")]
pub fn keep_menu(menu: Menu) {
    BAR.set(Some(menu));
}

#[cfg(target_os = "macos")]
pub fn shortcut_item(id: &str, text: &str, keys: &str) -> MenuItem {
    MenuItem::with_id(id, text, true, keys.parse().ok())
}

/// Menu events arrive on their own terms, so they are handed to the window's thread.
pub fn listen(app: &App) {
    let weak: Weak<App> = app.as_weak();
    MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
        let id = event.id().0.clone();
        let _ = weak.upgrade_in_event_loop(move |app| handle(&app, &id));
    }));
}

/// Whether the icon is shown at all: on macOS only when asked for, elsewhere always, since a window closed there
/// has no other way back.
pub fn wanted() -> bool {
    !cfg!(target_os = "macos") || crate::preferences::get().menu_bar_icon
}

/// The icon taken away, as the settings ask.
pub fn remove() {
    TRAY.set(None);
}

/// After the event loop has started: macOS will not take a tray icon sooner.
pub fn install(app: &App) {
    if !wanted() {
        remove();
        return;
    }
    let menu = Menu::new();
    let open = item(OPEN, &app.get_word_open());
    let compose = item(menu::COMPOSE, &app.get_word_compose());
    let sync = item(menu::SYNC, &app.get_word_sync());
    let quit = item(QUIT, &app.get_word_quit());
    if menu.append_items(&[&open, &compose, &sync, &PredefinedMenuItem::separator(), &quit]).is_err() {
        return;
    }
    let mut builder =
        TrayIconBuilder::new().with_menu(Box::new(menu)).with_menu_on_left_click(false).with_tooltip(NAME);
    if let Some(icon) = icon() {
        // On macOS the menu bar colours the icon itself, light or dark.
        #[cfg(target_os = "macos")]
        let with_icon = builder.with_icon_templated(icon);
        #[cfg(not(target_os = "macos"))]
        let with_icon = builder.with_icon(icon);
        builder = with_icon;
    }
    // The panel reads the icon from a file, and of the sandbox's files it sees only those in the shared folder.
    #[cfg(target_os = "linux")]
    if let Some(folder) = crate::sandbox::shared_folder() {
        builder = builder.with_temp_dir_path(folder.join("tray-icon"));
    }
    match builder.build() {
        Ok(tray) => TRAY.set(Some(tray)),
        Err(_) => log::error!("no tray icon"),
    }
    let weak = app.as_weak();
    TrayIconEvent::set_event_handler(Some(move |event| {
        if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
            let _ = weak.upgrade_in_event_loop(|app| crate::bring_back::bring_back(&app));
        }
    }));
}

fn count_text(unread: u64) -> Option<String> {
    match unread {
        0 => None,
        1..=MAX_SHOWN => Some(unread.to_string()),
        _ => Some(format!("{MAX_SHOWN}+")),
    }
}

/// The title shows on macOS and Linux only, and the tooltip is all Windows has.
pub fn show_unread(_app: &App, count: u64) {
    log::debug!("unread shown: {count}");
    let text = count_text(count);
    TRAY.with_borrow(|tray| {
        if let Some(tray) = tray {
            let tooltip = text.as_ref().map_or_else(|| NAME.to_string(), |text| format!("{NAME} ({text})"));
            tray.set_title(text.as_deref());
            let _ = tray.set_tooltip(Some(tooltip));
        }
    });
    dock_badge(text.as_deref());
}

#[cfg(target_os = "macos")]
fn dock_badge(text: Option<&str>) {
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSApplication;
    use objc2_foundation::NSString;

    let Some(marker) = MainThreadMarker::new() else {
        log::warn!("the Dock badge was asked for off the main thread");
        return;
    };
    let label = text.map(NSString::from_str);
    NSApplication::sharedApplication(marker).dockTile().setBadgeLabel(label.as_deref());
}

#[cfg(not(target_os = "macos"))]
const fn dock_badge(_text: Option<&str>) {}

fn plain_choices(options: &[String]) -> Vec<Entry> {
    options.iter().enumerate().map(|(position, option)| Entry::item(format!("{CHOICE}{position}"), option)).collect()
}

fn marked_choices(options: &[String], marked: Option<usize>) -> Vec<Entry> {
    options
        .iter()
        .enumerate()
        .map(|(position, option)| Entry::tick(format!("{CHOICE}{position}"), option, Some(position) == marked))
        .collect()
}

/// A list to pick from, at the pointer.
pub fn choose(app: &App, options: &[String], chosen: impl FnOnce(&App, usize) + 'static) {
    let entries = plain_choices(options);
    CHOOSING.set(Some(Box::new(chosen)));
    show(app, &entries);
}

/// The same, with `marked` ticked: the one in use.
pub fn choose_marked(app: &App, options: &[String], marked: Option<usize>, chosen: impl FnOnce(&App, usize) + 'static) {
    let entries = marked_choices(options, marked);
    CHOOSING.set(Some(Box::new(chosen)));
    show(app, &entries);
}

pub fn show_more(app: &App) {
    let mut entries = vec![
        Entry::item(DETAILS, app.get_word_details().as_str()),
        Entry::item(PROTECTION, app.get_word_protection().as_str()),
        Entry::item(HEADERS, app.get_word_headers().as_str()),
        Entry::item(SOURCE, app.get_word_source().as_str()),
        Entry::Rule,
        Entry::item(SAVE_EML, app.get_word_save_eml().as_str()),
        Entry::item(PRINT, app.get_word_print().as_str()),
        Entry::item(COPY_PICTURE, app.get_word_copy_picture().as_str()),
    ];
    if mail_picture::can_share() {
        entries.push(Entry::item(SHARE, app.get_word_share().as_str()));
    }
    entries.push(Entry::item(BLOCK, app.get_word_block_sender().as_str()));
    show(app, &entries);
}

pub fn show_action_menu(app: &App, kind: &str) {
    let entries = match kind {
        "snooze" => vec![
            Entry::item(LATER, app.get_word_later().as_str()),
            Entry::item(TOMORROW, app.get_word_tomorrow().as_str()),
            Entry::item(NEXT_WEEK, app.get_word_next_week().as_str()),
        ],
        "move" => crate::categories::move_targets(app)
            .into_iter()
            .map(|(id, name)| {
                let name = if id == "inbox" { app.get_word_inbox().to_string() } else { name };
                Entry::item(format!("{MOVE}{id}"), name)
            })
            .collect(),
        _ => {
            let applied = view::current_labels();
            view::labels()
                .into_iter()
                .map(|(id, name)| {
                    let on = applied.contains(&id);
                    Entry::tick(format!("{LABEL}{id}"), name, on)
                })
                .collect()
        }
    };
    show(app, &entries);
}

pub fn show_from_menu(window: &slint::Window, addresses: &[String]) {
    let entries: Vec<Entry> = addresses.iter().map(|email| Entry::item(format!("{FROM}{email}"), email)).collect();
    show_in(window, &entries);
}

fn show(app: &App, entries: &[Entry]) {
    show_in(app.window(), entries);
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn system_menu(entries: &[Entry]) -> Option<Menu> {
    let menu = Menu::new();
    for entry in entries {
        let added = match entry {
            Entry::Item { id, text, tick: None } => menu.append(&MenuItem::with_id(id, text, true, None)),
            Entry::Item { id, text, tick: Some(on) } => menu.append(&CheckMenuItem::with_id(id, text, true, *on, None)),
            Entry::Rule => menu.append(&PredefinedMenuItem::separator()),
        };
        added.ok()?;
    }
    Some(menu)
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn show_in(window: &slint::Window, entries: &[Entry]) {
    let Some(menu) = system_menu(entries) else { return };
    let window = window.window_handle();
    let Ok(handle) = window.window_handle() else { return };
    match handle.as_raw() {
        // Safety: the view belongs to the open window, which outlives this call on its own thread.
        #[cfg(target_os = "macos")]
        // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage
        RawWindowHandle::AppKit(view) => unsafe {
            menu.show_context_menu_for_nsview(view.ns_view.as_ptr(), None);
        },
        // Safety: as above, for the window's handle.
        #[cfg(target_os = "windows")]
        // nosemgrep: rust.lang.security.unsafe-usage.unsafe-usage
        RawWindowHandle::Win32(window) => unsafe {
            menu.show_context_menu_for_hwnd(window.hwnd.get(), None);
        },
        _ => {}
    }
    MORE.set(Some(menu));
}

#[cfg(target_os = "linux")]
fn show_in(window: &slint::Window, entries: &[Entry]) {
    crate::popup::show(window, entries, |id| {
        if let Some(app) = actions::main_window() {
            handle(&app, id);
        }
    });
}

#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
fn show_in(_window: &slint::Window, _entries: &[Entry]) {}

#[cfg(test)]
mod tests;
