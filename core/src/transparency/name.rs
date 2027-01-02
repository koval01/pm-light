//! How Proton writes a name in the tree: every way to write one address ends at the same place.

/// The name of an address: without what follows a plus, and without dots, lines and underscores before the `@`. That
/// is how Proton's own domains take mail, and the tree has it for every domain.
#[must_use]
pub fn of_address(email: &str) -> String {
    let (local, domain) = email.rsplit_once('@').unwrap_or((email, ""));
    let plain = local.split('+').next().unwrap_or_default().replace(['.', '_', '-'], "");
    format!("{plain}@{domain}").to_lowercase()
}

/// The name under which the keys of a whole domain stand.
#[must_use]
pub fn of_domain(email: &str) -> String {
    let domain = email.rsplit_once('@').map_or("", |(_, domain)| domain);
    format!("@{domain}").to_lowercase()
}

#[cfg(test)]
mod tests;
