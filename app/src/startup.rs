//! Starting with the system.

use auto_launch::{AutoLaunch, AutoLaunchBuilder};
use std::path::{Path, PathBuf};

#[cfg(target_os = "windows")]
pub mod package;
#[cfg(target_os = "linux")]
pub mod portal;

const NAME: &str = "PM Light";
/// The name login items had before the app was renamed. One left under it would start the program from where it was,
/// and settings would say the app does not start with the system.
const FORMER_NAME: &str = "Proton Mail Light";
/// Passed by the login item, so that the app starts in the tray.
pub const HIDDEN: &str = "--hidden";

pub fn started_hidden() -> bool {
    #[cfg(target_os = "windows")]
    if package::is_ours() && package::started_with_system() {
        return true;
    }
    crate::program::arguments().any(|argument| argument == HIDDEN)
}

/// On macOS the thing to start is the bundle around the program.
fn bundle_of(program: &Path) -> PathBuf {
    program
        .ancestors()
        .find(|path| path.extension().is_some_and(|extension| extension == "app"))
        .unwrap_or(program)
        .to_path_buf()
}

/// Where the login item starts the app from: the bundle on macOS, the program elsewhere.
fn place() -> Option<PathBuf> {
    Some(bundle_of(&crate::program::file()?))
}

fn launcher(path: &Path) -> Option<AutoLaunch> {
    launcher_named(NAME, path)
}

fn launcher_named(name: &str, path: &Path) -> Option<AutoLaunch> {
    let mut builder = AutoLaunchBuilder::new();
    builder.set_app_name(name).set_app_path(&path.to_string_lossy()).set_args(&[HIDDEN]);
    #[cfg(target_os = "macos")]
    builder.set_macos_launch_mode(auto_launch::MacOSLaunchMode::LaunchAgent);
    builder.build().ok()
}

/// Whether another account may change what is at `path`, or put something there once it is gone: a folder on the way
/// that anyone may write to, as `/tmp` or `/Users/Shared`, which a restart may also empty. The login item would then
/// start their program as this person. What cannot be read is taken for such a place.
#[cfg(unix)]
fn others_may_change(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt as _;
    /// Writing, for anyone at all.
    const ANYONE_WRITES: u32 = 0o002;
    let Ok(path) = std::fs::canonicalize(path) else { return true };
    path.ancestors()
        .any(|step| std::fs::metadata(step).map_or(true, |about| about.permissions().mode() & ANYONE_WRITES != 0))
}

/// Windows grants by lists of rights, not read here: a program installed for all users or in this person's own
/// folders is not another account's to change.
#[cfg(not(unix))]
const fn others_may_change(_path: &Path) -> bool {
    false
}

pub fn enabled() -> bool {
    #[cfg(target_os = "linux")]
    if crate::sandbox::name().is_some() {
        return portal::enabled();
    }
    #[cfg(target_os = "windows")]
    if package::is_ours() {
        return package::enabled();
    }
    place().and_then(|path| launcher(&path)).is_some_and(|launcher| launcher.is_enabled().unwrap_or(false))
}

pub fn set(on: bool) -> bool {
    #[cfg(target_os = "windows")]
    if package::is_ours() {
        return package::set(on);
    }
    let Some(path) = place() else { return false };
    if on && others_may_change(&path) {
        log::warn!("no login item: the app runs from a folder another account may write to");
        return false;
    }
    launcher(&path).is_some_and(|launcher| if on { launcher.enable() } else { launcher.disable() }.is_ok())
}

/// A login item, as far as carrying one over needs it.
trait Item {
    fn is_on(&self) -> bool;
    fn take_away(&self) -> bool;
}

impl Item for AutoLaunch {
    fn is_on(&self) -> bool {
        self.is_enabled().unwrap_or(false)
    }

    fn take_away(&self) -> bool {
        self.disable().is_ok()
    }
}

/// What became of a login item under the former name.
#[derive(Debug, PartialEq, Eq)]
enum Carried {
    /// There was none: nothing changes.
    Nothing,
    /// It went, and one under the current name starts the program from where it is now.
    Moved,
    /// It went, and the current one could not be made: the app no longer starts with the system.
    Dropped,
    /// It could not be taken away: both are left as they were.
    Stuck,
}

/// The former item goes first, so that the system never starts two copies, and the current one is made only once it
/// is gone.
fn carry(former: &impl Item, make_current: impl FnOnce() -> bool) -> Carried {
    if !former.is_on() {
        return Carried::Nothing;
    }
    if !former.take_away() {
        return Carried::Stuck;
    }
    if make_current() { Carried::Moved } else { Carried::Dropped }
}

/// Moves a login item made under the former name to the current one, at start and off the window's thread.
pub fn carry_over() {
    // The former name never came as a Flatpak, and in its sandbox there is no login item to find.
    #[cfg(target_os = "linux")]
    if crate::sandbox::name().is_some() {
        return;
    }
    // Nor as a package, which sees the item of a copy outside it, and may not touch it.
    #[cfg(target_os = "windows")]
    if package::is_ours() {
        return;
    }
    let spawned = std::thread::Builder::new().name("login item".to_string()).spawn(|| {
        crate::guard::contain("login item", || {
            let Some(former) = place().and_then(|path| launcher_named(FORMER_NAME, &path)) else { return };
            match carry(&former, || set(true)) {
                Carried::Nothing => {}
                Carried::Moved => log::info!("the login item of the former name was moved to the current one"),
                Carried::Dropped => log::warn!("the login item of the former name went, and no new one was made"),
                Carried::Stuck => log::warn!("the login item of the former name could not be taken away"),
            }
        });
    });
    if spawned.is_err() {
        log::warn!("the login item was not looked at: no thread");
    }
}

#[cfg(test)]
mod tests;
