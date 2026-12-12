//! The Flatpak's files against the rest of the project: what the app may do outside its sandbox, the compiler it is
//! built with, and the one name its files share.

#![allow(clippy::expect_used, reason = "a test that cannot read its files must fail")]

use std::{fs, path::Path};

const ID: &str = "io.github.koval01.pm-light";

/// Everything the sandbox lets through. A new line here is a new right of the app over the person's computer: it has to
/// be needed, and is written down with its reason in the manifest.
const RIGHTS: [&str; 8] = [
    "--share=network",
    "--socket=x11",
    "--share=ipc",
    "--device=dri",
    "--socket=pulseaudio",
    "--talk-name=org.freedesktop.secrets",
    "--talk-name=org.freedesktop.Notifications",
    "--talk-name=org.kde.StatusNotifierWatcher",
];

fn read(path: &str) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("the project");
    fs::read_to_string(root.join(path)).expect(path)
}

fn manifest() -> String {
    read(&format!("packaging/flatpak/{ID}.yml"))
}

fn between<'a>(text: &'a str, start: &str, end: &str) -> Vec<&'a str> {
    text.split(start).skip(1).filter_map(|rest| rest.split(end).next()).collect()
}

#[test]
fn the_sandbox_lets_through_only_what_is_listed() {
    let manifest = manifest();
    let rights: Vec<&str> = manifest
        .lines()
        .filter_map(|line| line.trim().strip_prefix("- "))
        .filter(|line| line.starts_with("--"))
        .collect();
    assert_eq!(rights, RIGHTS);
}

#[test]
fn it_is_built_with_the_compiler_the_project_pins() {
    let pinned = read("rust-toolchain.toml");
    let version = between(&pinned, "channel = \"", "\"").first().copied().expect("a version").to_string();
    let manifest = manifest();
    let used = between(&manifest, "https://static.rust-lang.org/dist/rust-", "-unknown-linux-gnu.tar.xz");
    assert_eq!(used, [format!("{version}-x86_64"), format!("{version}-aarch64")]);
}

#[test]
fn one_name_is_used_throughout() {
    let manifest = manifest();
    assert!(manifest.contains(&format!("\nid: {ID}\n")));
    let about = read(&format!("packaging/flatpak/{ID}.metainfo.xml"));
    assert_eq!(between(&about, "<id>", "</id>"), [ID]);
    assert_eq!(between(&about, "<launchable type=\"desktop-id\">", "</launchable>"), [format!("{ID}.desktop")]);
    assert!(read("scripts/pack-flatpak.sh").contains(&format!("\nid={ID}\n")));
}

#[test]
fn the_store_is_told_that_the_app_is_not_protons() {
    let about = read(&format!("packaging/flatpak/{ID}.metainfo.xml"));
    let text = about.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(text.contains("It is not affiliated with Proton AG"));
    assert_eq!(between(&about, "<summary>", "</summary>"), ["Unofficial client for Proton Mail"]);
}

/// A version in the changelog with a date is a release, and the store lists the same ones.
#[test]
fn the_store_lists_every_release() {
    let changelog = read("CHANGELOG.md");
    let released: Vec<String> = changelog
        .lines()
        .filter_map(|line| line.strip_prefix("## ["))
        .filter_map(|line| line.split_once("] - "))
        .map(|(version, date)| format!("version=\"{version}\" date=\"{}\"", date.trim()))
        .collect();
    assert!(!released.is_empty());
    let about = read(&format!("packaging/flatpak/{ID}.metainfo.xml"));
    assert_eq!(between(&about, "<release ", "/>"), released);
}
