//! Fonts for the signs no text font draws: arrows, stars, ticks, envelopes.
//!
//! The system is asked for one more font by script, and such signs belong to none: they came out as the box of a
//! missing letter. Each script mail is written in gets the fonts below after the system's own.

use blitz_dom::FontContext;
use parley::fontique::{FallbackKey, Script};

/// Those of macOS, then of Windows, then of Linux. The ones a system lacks are passed over.
const FAMILIES: [&str; 11] = [
    "Menlo",
    "Apple Symbols",
    "Zapf Dingbats",
    "Arial Unicode MS",
    "STIX Two Math",
    "Segoe UI Symbol",
    "Segoe UI Historic",
    "DejaVu Sans",
    "Noto Sans Symbols",
    "Noto Sans Symbols 2",
    "Noto Sans Symbols2",
];
/// `Zyyy` is a run of signs alone; the rest take the signs among their letters along.
const SCRIPTS: [&[u8; 4]; 14] = [
    b"Zyyy", b"Zinh", b"Latn", b"Cyrl", b"Grek", b"Hebr", b"Arab", b"Hani", b"Hira", b"Kana", b"Hang", b"Deva",
    b"Thai", b"Armn",
];

pub fn add(context: &mut FontContext) {
    let families: Vec<_> = FAMILIES.iter().filter_map(|name| context.collection.family_id(name)).collect();
    for script in SCRIPTS {
        let key = FallbackKey::from(Script::from_bytes(*script));
        let own: Vec<_> = context.collection.fallback_families(key).collect();
        let more = families.iter().copied().filter(|family| !own.contains(family));
        context.collection.set_fallbacks(key, own.iter().copied().chain(more));
    }
}
