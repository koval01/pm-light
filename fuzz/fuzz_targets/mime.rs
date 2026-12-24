//! A raw message as it comes from a sender: MIME parts, encodings and headers, the details shown of them, and the
//! same message imported from a file.
#![no_main]

use libfuzzer_sys::fuzz_target;
use pm_light_core::{
    details::details_of,
    import::pgp_mime,
    mime::{decode_encoded_words, parse_mime},
};

fuzz_target!(|raw: &[u8]| {
    let _ = parse_mime(raw);
    if let Ok(header) = std::str::from_utf8(raw) {
        let _ = decode_encoded_words(header);
        let _ = details_of(header);
        let _ = pgp_mime(header, "-----BEGIN PGP MESSAGE-----", "boundary");
    }
});
