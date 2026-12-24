//! The log of sign-ins on the page of security. Where each came from stays covered if the person chose so.

use super::{
    Ctx,
    rows::{self, SettingsRow, entry, fact, section, segmented},
};
use crate::{
    SettingsSection,
    private_details::{Private, covered},
};
use pm_light_core::model::AuthLogEntry;

/// The events people meet most. The rest show the server's own description.
fn log_label(ctx: &Ctx, entry: &AuthLogEntry) -> String {
    let key = match entry.event {
        0 => "log.failedPassword",
        1 => "log.signedIn",
        2 => "log.signedOut",
        3 => "log.failed2fa",
        4 => "log.awaiting2fa",
        9 => "log.blocked",
        70 => "log.revokedAll",
        71 => "log.revokedOne",
        _ => return entry.description.clone(),
    };
    ctx.say(key)
}

fn log_row(ctx: &Ctx, line: &AuthLogEntry) -> SettingsRow {
    let place: Vec<&str> = [line.ip.as_str(), line.location.as_str(), line.device.as_str()]
        .into_iter()
        .filter(|text| !text.is_empty())
        .collect();
    SettingsRow {
        bad: line.failed,
        hidden: covered(Private::SignIns),
        value: place.join(" · ").into(),
        ..entry("", &log_label(ctx, line), &rows::moment(line.time))
    }
}

/// How much Proton keeps of the sign-ins, and what it kept.
pub fn section_of(ctx: &Ctx, mode: u64, entries: &[AuthLogEntry]) -> SettingsSection {
    let modes = ["security.logOff", "security.logBasic", "security.logAdvanced"].map(|key| ctx.say(key)).to_vec();
    let mut lines = vec![segmented("log-mode", "", modes, usize::try_from(mode).unwrap_or(0))];
    if mode > 0 && !entries.is_empty() {
        let mut head = fact(&ctx.say_with("security.logEntries", &[("count", &entries.len().to_string())]), "");
        head.id = "log-clear".into();
        head.button = ctx.say("security.logClear").into();
        lines.push(head);
        lines.extend(entries.iter().map(|line| log_row(ctx, line)));
    }
    section("", &ctx.say("security.log"), "", lines)
}
