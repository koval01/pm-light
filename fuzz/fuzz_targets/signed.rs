//! Signed files a stranger sends: CMS in DER, BER, PEM or Base64, beside a file or holding one, and S/MIME mail.
#![no_main]

use libfuzzer_sys::fuzz_target;
use pm_light_core::proofs::signed;

fuzz_target!(|input: (&[u8], Option<&[u8]>)| {
    let (signature, content) = input;
    let _ = signed::is_mail(signature);
    let _ = signed::is_signature(signature);
    let _ = signed::check(signature, content);
});
