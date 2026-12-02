//! The languages of the interface: which there are, which this computer can draw, and the choice of one.

use super::Ctx;
use crate::{App, look, menu, preferences, tray};

/// In the order of their own names, with those of other scripts last. Portuguese is Brazil's.
const LANGUAGES: [(&str, &str); 7] = [
    ("de", "language.de"),
    ("en", "language.en"),
    ("es", "language.es"),
    ("fr", "language.fr"),
    ("pt", "language.pt"),
    ("ru", "language.ru"),
    ("ja", "language.ja"),
];

/// The key of a language's name, or English's for one the app does not speak.
pub(super) fn name_of(language: &str) -> &'static str {
    LANGUAGES.iter().find(|(code, _)| *code == language).map_or("language.en", |(_, key)| key)
}

/// The languages this computer can draw.
pub fn languages() -> Vec<(&'static str, &'static str)> {
    LANGUAGES.into_iter().filter(|(code, _)| *code != "ja" || crate::japanese::font().is_some()).collect()
}

/// The menus are the system's, so they have to be made again in the new language.
pub fn choose_language(app: &App, code: &str) {
    preferences::change(|preferences| preferences.language = code.to_string());
    look::apply_language();
    look::apply(app);
    menu::install(app);
    tray::install(app);
}

pub(super) fn pick(ctx: &Ctx, app: &App) {
    let current = look::language();
    let offered = languages();
    let marked = offered.iter().position(|(code, _)| *code == current);
    let names: Vec<String> = offered.iter().map(|(_, key)| ctx.say(key)).collect();
    let ctx = ctx.clone();
    tray::choose_marked(app, &names, marked, move |app, chosen| {
        choose_language(app, offered.get(chosen).map_or("en", |(code, _)| code));
        super::language_changed(&ctx);
        super::app_pages::language(&ctx);
    });
}
