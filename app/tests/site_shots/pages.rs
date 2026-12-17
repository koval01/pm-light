//! Settings as the site shows them: how the window looks, the OpenPGP keys, and Tor with its circuit. Rows are made as
//! `app/src/settings` makes them, their texts asked of the window by key so that they come in the page's language.

use super::scenes::model;
use crate::ui::{App, Say, Settings, SettingsRow, SettingsSection, TabRow};
use slint::{ComponentHandle, SharedString};

/// A tab: its id, the key of its title, and its icon.
type Tab = (&'static str, &'static str, &'static str);

/// The tabs as `app/src/settings/tabs.rs` lists them, by group.
const GROUPS: [(&str, &[Tab]); 4] = [
    (
        "tabs.groupAccount",
        &[
            ("overview", "tabs.overview", "house"),
            ("subscription", "tabs.subscription", "credit-card"),
            ("recovery", "tabs.recovery", "key-round"),
            ("account", "tabs.account", "user-round"),
            ("language", "tabs.language", "languages"),
            ("appearance", "tabs.appearance", "palette"),
            ("security", "tabs.security", "shield"),
        ],
    ),
    (
        "tabs.groupMail",
        &[
            ("messages", "tabs.messages", "mail"),
            ("privacy", "tabs.privacy", "shield-check"),
            ("folders", "tabs.folders", "folder"),
            ("filters", "tabs.filters", "funnel"),
            ("encryption", "tabs.encryption", "lock-keyhole"),
        ],
    ),
    ("tabs.groupOrganization", &[("multiUser", "tabs.multiUser", "users")]),
    (
        "tabs.groupApp",
        &[
            ("application", "tabs.application", "monitor"),
            ("connection", "tabs.connection", "activity"),
            ("tor", "tabs.tor", "circuit"),
            ("journal", "tabs.journal", "scroll-text"),
            ("about", "tabs.about", "info"),
        ],
    ),
];

fn row(kind: i32) -> SettingsRow {
    SettingsRow { kind, enabled: true, ..SettingsRow::default() }
}

fn texts(list: Vec<SharedString>) -> slint::ModelRc<SharedString> {
    model(list)
}

fn section(title: SharedString, rows: Vec<SettingsRow>) -> SettingsSection {
    SettingsSection { title, rows: model(rows), ..SettingsSection::default() }
}

/// Settings open at `tab`, with `sections` on its page.
fn open(app: &App, tab: &str, sections: Vec<SettingsSection>) {
    let say = |key: &str| app.global::<Say>().invoke_text(key.into());
    let mut tabs = Vec::new();
    for (group, members) in GROUPS {
        let mut heading = say(group);
        for (id, title, icon) in members {
            if *id == tab {
                app.global::<Settings>().set_title(say(title));
            }
            tabs.push(TabRow {
                id: (*id).into(),
                title: say(title),
                icon: (*icon).into(),
                heading: std::mem::take(&mut heading),
            });
        }
    }
    let settings = app.global::<Settings>();
    settings.set_tab(tab.into());
    settings.set_tabs(model(tabs));
    settings.set_sections(model(sections));
    settings.set_loading(false);
    settings.set_open(true);
}

fn appearance(app: &App) -> Vec<SettingsSection> {
    let say = |key: &str| app.global::<Say>().invoke_text(key.into());
    let words = |keys: &[&str]| texts(keys.iter().map(|key| say(key)).collect());
    let pick = |title: &str, options: &[&str], selected: i32| SettingsRow {
        title: say(title),
        options: words(options),
        selected,
        ..row(2)
    };
    let palettes = ["look.blue", "look.graphite", "look.forest", "look.plum", "look.sand", "look.contrast"];
    vec![
        section(
            say("look.colors"),
            vec![
                pick("settings.theme", &["settings.themeSystem", "settings.themeLight", "settings.themeDark"], 0),
                SettingsRow { kind: 3, ..pick("look.palette", &palettes, 0) },
            ],
        ),
        section(
            say("look.sizes"),
            vec![
                SettingsRow {
                    title: say("look.zoom"),
                    options: texts(["90%", "100%", "110%", "125%"].map(SharedString::from).to_vec()),
                    selected: 1,
                    ..row(2)
                },
                pick("look.density", &["look.comfortable", "look.compact"], 0),
                pick("look.mailText", &["look.small", "look.normal", "look.large"], 1),
            ],
        ),
        section(
            say("look.window"),
            vec![
                pick("look.layout", &["look.columns", "look.rows"], 0),
                pick("look.listStyle", &["look.pages", "look.oneList"], 1),
            ],
        ),
    ]
}

fn encryption(app: &App) -> Vec<SettingsSection> {
    let say = |key: &str| app.global::<Say>().invoke_text(key.into());
    let key = |name: SharedString, fingerprint: &str, primary: bool| SettingsRow {
        title: name,
        detail: fingerprint.into(),
        mono: true,
        ruled: true,
        tag: if primary { say("keys.primary") } else { SharedString::default() },
        ..row(0)
    };
    let flag = |title: &str, hint: &str, on: bool| SettingsRow { title: say(title), detail: say(hint), on, ..row(1) };
    vec![
        section(
            SharedString::default(),
            vec![
                SettingsRow { detail: say("keys.about"), ..row(4) },
                key(say("keys.account"), "b8a01a258f2ae0f2e6c5e72f876555c65af76dd6", true),
                key("ann@example.com".into(), "9d4f2c7a31e8b05f6c1a7e3d48b2f90c5e6a1d37", true),
            ],
        ),
        section(
            say("mail.pgp"),
            vec![
                flag("mail.sign", "mail.signHint", true),
                flag("mail.attachPublicKey", "mail.attachPublicKeyHint", false),
                SettingsRow {
                    title: say("mail.pgpScheme"),
                    options: texts(vec![say("mail.pgpMime"), say("mail.pgpInline")]),
                    ..row(2)
                },
            ],
        ),
    ]
}

fn tor(app: &App) -> Vec<SettingsSection> {
    let say = |key: &str| app.global::<Say>().invoke_text(key.into());
    let hop = |title: &str, detail: &str, value: &str, rail: i32, own: bool| SettingsRow {
        title: say(title),
        detail: if detail.is_empty() { SharedString::default() } else { say(detail) },
        value: value.into(),
        selected: rail,
        on: own,
        ..row(18)
    };
    let onion = "mail-api.protonmailrmez3lotccipshtkleegetolb73fuirgj7r4o4vfu7ozyd.onion";
    vec![
        section(SharedString::default(), vec![SettingsRow { detail: say("connection.torAbout"), ..row(4) }]),
        section(
            SharedString::default(),
            vec![
                SettingsRow { title: say("connection.tor"), detail: say("connection.torHint"), on: true, ..row(1) },
                SettingsRow {
                    title: say("connection.torRoute"),
                    options: texts(vec![say("connection.torOnion"), say("connection.torExit")]),
                    ..row(2)
                },
                SettingsRow { title: say("connection.torState"), value: "Tor · DE → NL → CH".into(), ..row(0) },
                hop("connection.torYou", "connection.torYouDetail", "", 1, true),
                hop("connection.torEntry", "connection.torEntryDetail", "DE · 192.0.2.7", 0, false),
                hop("connection.torMiddle", "connection.torMiddleDetail", "NL · 198.51.100.4", 0, false),
                hop("connection.torMeeting", "connection.torMeetingDetail", "CH · 203.0.113.9", 4, false),
                hop("connection.torProtonRelays", "connection.torProtonRelaysDetail", "", 12, false),
                SettingsRow { text: onion.into(), ..hop("connection.torProton", "", "", 10, true) },
                SettingsRow { button: say("connection.torNew"), ..row(7) },
            ],
        ),
    ]
}

/// Pictures of settings, each passed to `shoot` by its name.
pub fn settings(app: &App, shoot: &mut impl FnMut(&str)) {
    open(app, "appearance", appearance(app));
    shoot("appearance");
    open(app, "encryption", encryption(app));
    shoot("encryption");
    open(app, "tor", tor(app));
    shoot("tor");
    app.global::<Settings>().set_open(false);
}
