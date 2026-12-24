//! A DNS answer: from the server chosen, over HTTPS or plain DNS, or from someone on the network answering in its place.
#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|bytes: &[u8]| {
    pm_light_core::fuzzing::dns_answer(bytes);
});
