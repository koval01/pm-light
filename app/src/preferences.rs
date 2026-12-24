//! What belongs to this computer and not to the account. A field a file does not have takes its default, so a file
//! written by an older build keeps what it has.

use parking_lot::Mutex;
use pm_light_core::print::PrintOptions;
use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf, sync::LazyLock};

const FILE: &str = "preferences.json";
const DEFAULT_AUTO_LOCK_MINUTES: u64 = 5;
const DEFAULT_ZOOM: u32 = 100;

#[expect(clippy::struct_excessive_bools, reason = "each is one switch of the settings")]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Preferences {
    pub window: Option<crate::window_place::WindowPlace>,
    pub auto_lock_minutes: u64,
    pub notifications: bool,
    /// Whether a notification names the sender and the subject. Without it, only how many came.
    pub notification_details: bool,
    pub zoom: u32,
    pub close_to_tray: bool,
    /// Keeps read mail on disk, encrypted, for the next start.
    pub mail_on_disk: bool,
    /// An IANA name. Empty means the system's zone.
    pub time_zone: String,
    pub print: PrintOptions,
    /// 0 follows the system, 1 is light, 2 is dark.
    pub theme: u8,
    pub palette: u8,
    pub compact: bool,
    pub rows: bool,
    pub mail_text: u8,
    /// What draws an HTML mail: 0 the system's web view, 1 Blitz, inside the app (`page_view.rs`), the default.
    pub mail_engine: u8,
    /// Empty means the system's language.
    pub language: String,
    /// Whether everything goes through Tor. `None` until the person has been asked, at the first start.
    pub tor: Option<TorChoice>,
    /// Whom names are asked of when the way is direct: an id of `pm_light_core::dns::server::IDS`.
    pub dns: String,
    /// The person's own DNS server, as typed; kept while another is in use.
    pub dns_own: String,
    /// The tour of the window waits to be shown. Only a first start sets it: someone who used the app before has a
    /// file without it, which reads as false.
    pub tour_pending: bool,
    /// The one switch of versions before `shown_private`, for every private detail at once. Only read.
    pub hide_private: bool,
    /// The kinds of private details shown at once; any other stays covered until pointed at (`private_details.rs`).
    /// `None` in a file from before the kinds, where `hide_private` speaks for all of them.
    pub shown_private: Option<Vec<String>>,
    /// Whether the person was asked about it, once.
    pub cover_asked: bool,
    /// An icon in the menu bar, asked for on macOS, where the Dock is the way back to a closed window. Elsewhere the
    /// icon goes with `close_to_tray`: see `tray_icon`.
    pub menu_bar_icon: bool,
    /// Pictures of people from Gravatar, for senders with no logo. Off unless the person turns it on, after being
    /// told that Gravatar learns, in coded form, the addresses of the people who write to them.
    pub gravatar: bool,
    /// A folder a page at a time, or one list that grows as it is scrolled. `None` until the person has been asked,
    /// once, after the mailbox first opened; pages until then.
    pub list_pages: Option<bool>,
    /// How accounts that are not pinned are listed: 0 the latest first, 1 by name, 2 the most unread mail first.
    pub account_order: u8,
    /// Told that a picture of a mail leaves Proton's encryption, before the first was made.
    pub picture_warned: bool,
    /// Inside Flatpak's sandbox alone: the desktop agreed to start the app with the system (`startup/portal.rs`).
    pub starts_with_system: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TorChoice {
    pub on: bool,
    pub route: pm_light_core::tor::Route,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            window: None,
            auto_lock_minutes: DEFAULT_AUTO_LOCK_MINUTES,
            notifications: true,
            notification_details: true,
            zoom: DEFAULT_ZOOM,
            close_to_tray: true,
            mail_on_disk: true,
            time_zone: String::new(),
            print: PrintOptions::default(),
            theme: 0,
            palette: 0,
            compact: false,
            rows: false,
            mail_text: 1,
            mail_engine: 1,
            language: String::new(),
            tor: None,
            dns: "quad9".to_string(),
            dns_own: String::new(),
            tour_pending: false,
            hide_private: true,
            shown_private: None,
            cover_asked: false,
            menu_bar_icon: !cfg!(target_os = "macos"),
            gravatar: false,
            list_pages: None,
            account_order: 0,
            picture_warned: false,
            starts_with_system: false,
        }
    }
}

static CURRENT: LazyLock<Mutex<Preferences>> = LazyLock::new(|| Mutex::new(load()));

fn path() -> Option<PathBuf> {
    Some(dirs::config_dir()?.join(crate::guard::IDENTIFIER).join(FILE))
}

/// A file that does not read as preferences must not stop the app from starting.
fn parse(text: &str) -> Preferences {
    serde_json::from_str(text).unwrap_or_default()
}

fn load() -> Preferences {
    path().and_then(|path| fs::read_to_string(path).ok()).map_or_else(first_start, |text| parse(&text))
}

/// No file yet: the app has never run here, and the tour is offered once the mailbox opens.
fn first_start() -> Preferences {
    Preferences {
        tour_pending: true,
        shown_private: Some(crate::private_details::shown_at_first()),
        ..Preferences::default()
    }
}

fn save(preferences: &Preferences) {
    let Some(path) = path() else { return };
    let Ok(text) = serde_json::to_string_pretty(preferences) else { return };
    if let Some(folder) = path.parent() {
        let _ = fs::create_dir_all(folder);
    }
    if let Err(error) = fs::write(&path, text) {
        log::warn!("could not save preferences: {}", error.kind());
    }
}

impl Preferences {
    /// Whether the icon is shown: on macOS when asked for; elsewhere while a closed window stays in the tray, where
    /// the icon is its only way back. A window that closes the app needs none.
    pub const fn tray_icon(&self, macos: bool) -> bool {
        if macos { self.menu_bar_icon } else { self.close_to_tray }
    }
}

pub fn get() -> Preferences {
    CURRENT.lock().clone()
}

pub fn change(edit: impl FnOnce(&mut Preferences)) {
    let mut preferences = CURRENT.lock();
    edit(&mut preferences);
    save(&preferences);
}

#[cfg(test)]
mod tests;
