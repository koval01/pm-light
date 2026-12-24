//! What lies on disk under the app password: the sealed session and the count of wrong passwords. Anything with
//! access to the disk can change both.
#![no_main]

use libfuzzer_sys::fuzz_target;
use pm_light_core::vault::{self, Attempts, Envelope, KEY_BYTES};

fuzz_target!(|input: (&[u8], u64)| {
    let (saved, now) = input;
    if let Ok(envelope) = serde_json::from_slice::<Envelope>(saved) {
        let _ = vault::open(&[7; KEY_BYTES], &envelope);
        let _ = vault::salt_of(&envelope);
    }
    if let Ok(mut attempts) = serde_json::from_slice::<Attempts>(saved) {
        let _ = attempts.wait(now);
        attempts.failed(now);
        assert!(attempts.wait(now) <= vault::LONGEST_FREEZE);
    }
});
