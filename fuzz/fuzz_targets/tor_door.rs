//! What another program on this machine sends to a door to Tor: the one of the app's own clients, or of Proton's page.
#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|input: (bool, &[u8])| {
    let (of_the_page, bytes) = input;
    pm_light_core::fuzzing::tor_door(bytes, of_the_page);
});
