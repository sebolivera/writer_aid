//! Arbitrary bytes into `vault.json` parsing; parsed headers must round-trip.
#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    assert!(
        wa_vault::fuzzing::parse_header(data),
        "header round trip broken"
    );
});
