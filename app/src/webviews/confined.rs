//! WebKitGTK's own sandbox around the processes that draw pages: they see the system's libraries and fonts, none of
//! the person's files, and have no network of their own. WebKitGTK builds it with bubblewrap and leaves it off unless
//! asked.
//!
//! Where the system refuses such a sandbox, WebKitGTK does not go on without it: it ends the whole program. Ubuntu
//! refuses it to every program without an `AppArmor` profile, which the `.deb` brings (`packaging/linux/apparmor`).
//! So the same kind of sandbox is tried first with a program that does nothing, and where that fails the pages are
//! drawn as before, and the journal says so. In a Flatpak the pages stay inside Flatpak's sandbox.

use std::{
    process::{Command, Stdio},
    sync::Once,
    time::Instant,
};

/// By its whole path, as WebKitGTK starts it: never whatever a variable of the environment finds under that name.
const BUBBLEWRAP: &str = "/usr/bin/bwrap";
/// What WebKitGTK's sandbox asks of the system: every kind of separation, and mounts inside it.
const TRIAL: &[&str] = &[
    "--unshare-uts",
    "--unshare-pid",
    "--unshare-ipc",
    "--unshare-net",
    "--ro-bind",
    "/",
    "/",
    "--proc",
    "/proc",
    "--dev",
    "/dev",
    "--tmpfs",
    "/tmp",
    "--",
    "/usr/bin/true",
];

/// Turns the sandbox on for every webview, if the system allows it. To be called before the first context is made.
pub fn turn_on() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        if crate::sandbox::name().is_some() {
            log::info!("pages are drawn inside Flatpak's sandbox");
            return;
        }
        let began = Instant::now();
        if allowed(BUBBLEWRAP, TRIAL) {
            wry::sandbox_web_processes();
            log::info!("pages are drawn in WebKitGTK's sandbox, tried in {} ms", began.elapsed().as_millis());
        } else {
            log::warn!("this system allows no sandbox for pages: they are drawn without one");
        }
    });
}

fn allowed(program: &str, arguments: &[&str]) -> bool {
    Command::new(program)
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// Whether every page process there is has a view of the files and a network other than the program's. False with none.
pub fn pages_are_apart() -> bool {
    let pages = crate::memory::page_processes();
    !pages.is_empty() && pages.iter().all(|page| apart(&page.to_string(), "self"))
}

/// Whether two processes, by their names under `/proc`, share neither. What cannot be read counts as shared.
fn apart(one: &str, other: &str) -> bool {
    ["mnt", "net"].iter().all(|kind| {
        let space = |process: &str| std::fs::read_link(format!("/proc/{process}/ns/{kind}")).ok();
        space(one).zip(space(other)).is_some_and(|(one, other)| one != other)
    })
}

#[cfg(test)]
mod tests;
