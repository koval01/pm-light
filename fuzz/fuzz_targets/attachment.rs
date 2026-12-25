//! An attachment: a stranger's name, type and bytes, examined for what it really is, drawn if it is a picture, and stripped of metadata.
#![no_main]

use libfuzzer_sys::fuzz_target;
use pm_light_core::{file_kind, image_metadata::without_metadata};

fuzz_target!(|input: (&str, &str, &[u8])| {
    let (name, mime, data) = input;
    if let Some(file_kind::Shown::Picture(found)) = file_kind::examine(name, mime, data).shown {
        let _ = file_kind::picture(found, data);
    }
    let _ = without_metadata(data.to_vec());
});
