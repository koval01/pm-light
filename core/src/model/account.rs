//! What an account says about itself besides mail: its choices, referrals, SMTP tokens and organization.

use serde::Serialize;

/// What an account says about itself besides mail.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[expect(clippy::struct_excessive_bools, reason = "each is one of Proton's own switches, sent and read as such")]
pub struct UserChoices {
    pub telemetry: bool,
    pub crash_reports: bool,
    pub news: u64,
    pub breach_alerts_offered: bool,
    pub breach_alerts: bool,
    pub sentinel_offered: bool,
    pub sentinel: bool,
    pub invoice_text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ReferredState {
    Invited,
    SignedUp,
    Trial,
    Completed,
    Rewarded,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Referred {
    /// Only for those invited by mail.
    pub email: String,
    pub created_at: u64,
    pub state: ReferredState,
}

/// Amounts are in cents of `currency`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Referrals {
    pub link: String,
    pub reward_months: u64,
    pub reward_limit: u64,
    pub emails_left: u64,
    pub currency: String,
    pub for_you: u64,
    pub for_friend: u64,
    pub most: u64,
    pub people: Vec<Referred>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SmtpToken {
    pub id: String,
    pub name: String,
    pub address_id: String,
    pub created_at: u64,
    /// Zero if it was never used.
    pub last_used: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum MemberState {
    Disabled,
    Enabled,
    Invited,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Member {
    pub name: String,
    pub admin: bool,
    pub own: bool,
    pub state: MemberState,
    pub used_space: u64,
    pub max_space: u64,
}

/// What is used and what the plan allows, as pairs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Organization {
    pub name: String,
    pub members: (u64, u64),
    pub addresses: (u64, u64),
    pub domains: (u64, u64),
    pub space: (u64, u64),
    pub people: Vec<Member>,
}
