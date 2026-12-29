//! The state of Proton's tree of keys, a proof from it, and the certificate that makes it public.
#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|bytes: &[u8]| {
    pm_light_core::fuzzing::transparency(bytes);
});
