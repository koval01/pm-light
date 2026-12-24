//! What another program on this machine sends to the door to Tor, with passwords asked for and without.
#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|input: (bool, &[u8])| {
    let (with_passwords, bytes) = input;
    pm_light_core::fuzzing::tor_door(bytes, with_passwords);
});
