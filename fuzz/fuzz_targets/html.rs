//! A mail's HTML and CSS, cleaned for the reader and for the editor, read for its hints, and as plain text.
#![no_main]

use libfuzzer_sys::fuzz_target;
use pm_light_core::html::{
    clean_css, clean_signature, colours::sets_colours, for_editor, hints::hints, protect, without_embedded,
};
use pm_light_core::text::to_text;

fuzz_target!(|html: &str| {
    let _ = protect(html);
    let _ = for_editor(html);
    let _ = clean_signature(html);
    let _ = clean_css(html);
    let _ = without_embedded(html);
    let _ = hints(html);
    let _ = sets_colours(html);
    let _ = to_text(html);
});
