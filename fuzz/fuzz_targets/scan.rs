//! A scan or a PDF of a printed sheet, as anyone may hand one over to check its seal: pictures decoded, PDFs taken
//! apart for their pictures, codes read from them.
#![no_main]

use libfuzzer_sys::fuzz_target;
use pm_light_core::proofs::scan::read_sheets;

fuzz_target!(|bytes: &[u8]| {
    let _ = read_sheets(bytes);
});
