//! The font Japanese is drawn with. Inter has no Japanese, and the app brings no font that has: macOS and Windows come
//! with one, and on Linux there may be none. Without one the whole window would be blank, the settings that change the
//! language back with it, so Japanese is then neither offered nor taken from the system.

use std::sync::LazyLock;

/// Families that hold kana and Japanese kanji, the one the app prefers first.
#[cfg(target_os = "macos")]
const FAMILIES: &[&str] = &["Hiragino Sans"];
#[cfg(target_os = "windows")]
const FAMILIES: &[&str] = &["Yu Gothic UI"];
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
const FAMILIES: &[&str] = &[
    "Noto Sans CJK JP",
    "Noto Sans JP",
    "Source Han Sans JP",
    "IPAexGothic",
    "IPAPGothic",
    "IPAGothic",
    "VL PGothic",
    "VL Gothic",
    "TakaoPGothic",
    "BIZ UDPGothic",
];

/// The family this computer has, looked for once.
static FOUND: LazyLock<Option<&str>> = LazyLock::new(|| first_of(FAMILIES, installed));

fn first_of(families: &[&'static str], mut installed: impl FnMut(&str) -> bool) -> Option<&'static str> {
    families.iter().copied().find(|family| installed(family))
}

/// Part of macOS, and of every Windows the app runs on.
#[cfg(any(target_os = "macos", target_os = "windows"))]
const fn installed(_family: &str) -> bool {
    true
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn installed(family: &str) -> bool {
    use fontique::{Collection, CollectionOptions};
    Collection::new(CollectionOptions { shared: false, system_fonts: true }).family_id(family).is_some()
}

pub fn font() -> Option<&'static str> {
    *FOUND
}

/// The language to speak when `wanted` is asked for.
pub fn speakable(wanted: String) -> String {
    speakable_with(wanted, || font().is_some())
}

/// Only Japanese asks for the fonts, since looking for them takes time at the start.
fn speakable_with(wanted: String, has_font: impl FnOnce() -> bool) -> String {
    if wanted == "ja" && !has_font() { "en".to_string() } else { wanted }
}

#[cfg(test)]
mod tests;
