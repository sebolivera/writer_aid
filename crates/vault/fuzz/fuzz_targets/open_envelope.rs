//! Arbitrary bytes into envelope opening; seal/open round trips and bit flips must hold.
#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    assert!(
        wa_vault::fuzzing::open_envelope(data),
        "envelope invariant broken"
    );
});
