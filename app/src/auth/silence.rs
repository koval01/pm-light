//! Who did not answer. A sign-in that gets no answer says only that; asking the DNS server once more tells a person whether
//! their network keeps the app from finding Proton at all, or from Proton alone. The sign-in itself is never repeated.

use super::{ERROR_NETWORK, ERROR_NO_DNS, ERROR_NO_TOR, ERROR_UNTRUSTED};
use pm_light_core::{
    Service,
    error::{Error, Result},
};

/// The code of the words for a failure that was silence, and nothing for any other.
pub async fn behind(service: &Service, error: &Error) -> Option<i32> {
    if !is_silence(error) {
        return None;
    }
    let through_tor = service.through_tor();
    // Under Tor the way out is Tor's: nothing more is asked.
    let dns = if through_tor { Ok(()) } else { service.ask_dns().await };
    let code = code_of(through_tor, &dns);
    log::warn!("a sign-in got no answer: words {code}");
    Some(code)
}

const fn is_silence(error: &Error) -> bool {
    matches!(error, Error::Network(_))
}

const fn code_of(through_tor: bool, dns: &Result<()>) -> i32 {
    match dns {
        _ if through_tor => ERROR_NO_TOR,
        Ok(()) => ERROR_NETWORK,
        Err(Error::Untrusted) => ERROR_UNTRUSTED,
        Err(_) => ERROR_NO_DNS,
    }
}

#[cfg(test)]
mod tests;
