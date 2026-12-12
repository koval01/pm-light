//! Flatpak's sandbox, when the app runs in one. There the app sees folders of its own where the system has others, so
//! what it shares with the system, or with another copy of itself, goes through the one folder both see at the same
//! path, and starting with the system is asked of the desktop (`startup/portal.rs`).

use std::path::{Path, PathBuf};

/// Flatpak puts this file at the root of every sandbox. Unlike a variable of the environment, whoever starts the
/// program outside a sandbox cannot set it without being able to write there.
#[cfg(target_os = "linux")]
const ABOUT: &str = "/.flatpak-info";
const SECTION: &str = "[Application]";
const NAME: &str = "name=";
const LONGEST: usize = 255;

/// The app's name in Flatpak, or `None` outside a sandbox.
#[cfg(target_os = "linux")]
pub fn name() -> Option<String> {
    name_in(&std::fs::read_to_string(ABOUT).ok()?)
}

/// A name becomes part of a path, so only what Flatpak allows in one is taken.
fn name_in(about: &str) -> Option<String> {
    let name = about
        .lines()
        .map(str::trim)
        .skip_while(|line| *line != SECTION)
        .skip(1)
        .take_while(|line| !line.starts_with('['))
        .find_map(|line| line.strip_prefix(NAME))?;
    let plain = name.len() <= LONGEST
        && name.contains('.')
        && name.split('.').all(|part| {
            !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
        });
    plain.then(|| name.to_string())
}

/// The folder Flatpak gives the app under the person's runtime folder: the same for every copy of it, at the same path
/// outside the sandbox.
#[cfg(target_os = "linux")]
pub fn shared_folder() -> Option<PathBuf> {
    Some(shared_under(&dirs::runtime_dir()?, &name()?))
}

fn shared_under(runtime: &Path, name: &str) -> PathBuf {
    runtime.join("app").join(name)
}

#[cfg(test)]
mod tests;
