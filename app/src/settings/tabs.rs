//! The order and names of Proton's own settings, so that nothing has to be learned twice.

use crate::TabRow;
use pm_light_core::ranking;

pub struct Tab {
    pub id: &'static str,
    pub title: &'static str,
    pub icon: &'static str,
    /// What else a search may find this tab by: the name of each setting on its page, and what else is looked for there.
    pub about: &'static [&'static str],
    /// Lives on Proton's site: the page there, under `/u/*/mail/`.
    pub web: &'static str,
}

const fn tab(id: &'static str, title: &'static str, icon: &'static str, about: &'static [&'static str]) -> Tab {
    Tab { id, title, icon, about, web: "" }
}

const fn web(id: &'static str, title: &'static str, icon: &'static str, web: &'static str) -> Tab {
    Tab { id, title, icon, about: &[], web }
}

pub const GROUPS: [(&str, &[Tab]); 4] = [
    (
        "tabs.groupAccount",
        &[
            tab("overview", "tabs.overview", "house", &["account.plan", "settings.signOut"]),
            tab("accounts", "tabs.accounts", "users", &["accounts.order", "accounts.add", "settings.signOut"]),
            tab(
                "subscription",
                "tabs.subscription",
                "credit-card",
                &["billing.methods", "billing.credit", "billing.invoices", "billing.invoiceDetails"],
            ),
            tab("recovery", "tabs.recovery", "key-round", &["recovery.phrase", "recovery.phone", "recovery.device"]),
            tab("account", "tabs.account", "user-round", &["security.2fa", "security.recovery", "sentinel.title"]),
            tab(
                "language",
                "tabs.language",
                "languages",
                &["settings.language", "time.title", "time.clock", "time.date", "time.weekStart", "time.zone"],
            ),
            tab(
                "appearance",
                "tabs.appearance",
                "palette",
                &[
                    "look.colors",
                    "settings.theme",
                    "look.palette",
                    "look.sizes",
                    "look.zoom",
                    "look.density",
                    "look.mailText",
                    "settings.reading",
                    "look.engine",
                    "look.window",
                    "look.layout",
                    "look.listStyle",
                    "look.closeToTray",
                    #[cfg(target_os = "macos")]
                    "look.menuBarIcon",
                ],
            ),
            tab(
                "security",
                "tabs.security",
                "shield",
                &[
                    "lock.section",
                    "lock.auto",
                    "lock.touchIdOption",
                    "sessions.title",
                    "security.log",
                    "news.title",
                    "privacy.title",
                    "privacy.telemetry",
                    "privacy.crashReports",
                    "privacy.breachAlerts",
                ],
            ),
            tab("referral", "tabs.referral", "gift", &["referral.link", "referral.people"]),
            web("import", "tabs.import", "file-input", "easy-switch"),
        ],
    ),
    (
        "tabs.groupMail",
        &[
            tab("apps", "tabs.apps", "download", &["apps.mobile", "apps.computer", "apps.bridge"]),
            tab(
                "messages",
                "tabs.messages",
                "mail",
                &[
                    "mail.layout",
                    "mail.viewMode",
                    "mail.pageSize",
                    "mail.stickyLabels",
                    "mail.almostAllMail",
                    "mail.folderColor",
                    "mail.inheritFolderColor",
                    "settings.reading",
                    "settings.nextOnMove",
                    "settings.autoDelete",
                    "mail.showMoved",
                    "settings.writing",
                    "settings.autoSaveContacts",
                    "settings.undoSend",
                    "mail.draftType",
                    "mail.direction",
                    "mail.composerMode",
                    "mail.fontFace",
                    "mail.fontSize",
                    "mail.protonFooter",
                    "settings.hideRemote",
                ],
            ),
            tab("categories", "tabs.categories", "inbox", &["categories.use", "categories.list"]),
            tab(
                "privacy",
                "tabs.privacy",
                "shield-check",
                &[
                    "mail.images",
                    "settings.hideRemote",
                    "mail.hideEmbedded",
                    "mail.hideSenderImages",
                    "mail.removeMetadata",
                    "mail.safety",
                    "settings.confirmLinks",
                    "mail.blockQuietly",
                    "mail.spamAction",
                ],
            ),
            tab(
                "identity",
                "tabs.identity",
                "id-card",
                &["settings.addresses", "settings.displayName", "settings.signature"],
            ),
            tab("folders", "tabs.folders", "folder", &["nav.folders", "nav.labels", "nav.name", "nav.rename"]),
            tab(
                "filters",
                "tabs.filters",
                "funnel",
                &[
                    "settings.filters",
                    "settings.filterAdd",
                    "settings.filterName",
                    "settings.filterIf",
                    "settings.filterContains",
                    "settings.filterThen",
                    "settings.filterMarkRead",
                    "settings.filterStar",
                    "senders.title",
                    "senders.add",
                    "senders.list",
                    "senders.show",
                ],
            ),
            tab(
                "forwarding",
                "tabs.forwarding",
                "forward",
                &[
                    "forwarding.title",
                    "settings.autoReply",
                    "settings.autoReplyOn",
                    "settings.autoReplyFrom",
                    "settings.autoReplyTo",
                    "compose.subject",
                    "settings.autoReplyMessage",
                ],
            ),
            tab("domains", "tabs.domains", "globe", &[]),
            tab(
                "encryption",
                "tabs.encryption",
                "lock-keyhole",
                &["keys.about", "mail.pgp", "mail.sign", "mail.attachPublicKey", "mail.pgpScheme", "mail.promptPin"],
            ),
            tab(
                "imap",
                "tabs.imap",
                "server",
                &["smtp.title", "smtp.bridgeTitle", "smtp.name", "smtp.address", "smtp.create"],
            ),
            tab("backup", "tabs.backup", "hard-drive-download", &["backup.get"]),
        ],
    ),
    (
        "tabs.groupOrganization",
        &[tab("multiUser", "tabs.multiUser", "users", &["org.users", "org.seats", "org.addresses", "org.domains"])],
    ),
    (
        "tabs.groupApp",
        &[
            tab(
                "application",
                "tabs.application",
                "monitor",
                &[
                    "settings.notifications",
                    "settings.notificationDetails",
                    "settings.autostart",
                    "cache.title",
                    "cache.keep",
                    "privacy.screenTitle",
                    "privacy.coverAccounts",
                    "privacy.coverSignIns",
                    "privacy.coverRecovery",
                    "privacy.coverPayment",
                    "privacy.gravatar",
                    "tour.title",
                    "tour.again",
                ],
            ),
            tab(
                "connection",
                "tabs.connection",
                "activity",
                &["connection.proton", "connection.dns", "dns.open", "connection.measure", "connection.torTitle"],
            ),
            tab("tor", "tabs.tor", "circuit", &["connection.tor", "connection.torRoute", "connection.torNew"]),
            tab("journal", "tabs.journal", "scroll-text", &["journal.copy", "journal.clear"]),
            #[cfg(feature = "proofs")]
            tab("printCheck", "tabs.printCheck", "shield-check", &["check.signedFiles", "check.scans", "print.seal"]),
            tab(
                "keyboard",
                "tabs.keyboard",
                "keyboard",
                &["settings.shortcuts", "settings.navigation", "settings.keyboard"],
            ),
            tab("about", "tabs.about", "info", &["about.licenseTitle", "about.componentsTitle"]),
        ],
    ),
];

pub fn all() -> impl Iterator<Item = &'static Tab> {
    GROUPS.iter().flat_map(|(_, tabs)| tabs.iter())
}

pub fn find(id: &str) -> Option<&'static Tab> {
    all().find(|tab| tab.id == id)
}

pub fn web_address(slug: &str) -> String {
    format!("https://account.proton.me/u/*/mail/{slug}")
}

/// The tabs a search left, group by group, without the groups it emptied.
pub fn shown(say: &dyn Fn(&str) -> String, query: &str) -> Vec<TabRow> {
    let tabs: Vec<&Tab> = all().collect();
    let texts: Vec<String> = tabs
        .iter()
        .map(|tab| std::iter::once(tab.title).chain(tab.about.iter().copied()).map(say).collect::<Vec<_>>().join(" "))
        .collect();
    let found = ranking::containing(&texts, query);
    let mut rows = Vec::new();
    for (group, members) in GROUPS {
        let mut heading = say(group);
        for member in members {
            if found.iter().filter_map(|position| tabs.get(*position)).any(|tab| tab.id == member.id) {
                rows.push(TabRow {
                    id: member.id.into(),
                    title: say(member.title).into(),
                    icon: member.icon.into(),
                    heading: std::mem::take(&mut heading).into(),
                });
            }
        }
    }
    rows
}

#[cfg(test)]
mod tests;
