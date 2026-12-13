//! Demo answers to the fingerprint calls.
//!
//! `?fingerprint` makes it available (off), `?fingerprint=on` available and on; without either
//! it is hidden, as on desktop. A browser has no sensor: the prompt always ends as if the
//! writer closed it.

use serde_json::Value;
use wa_api::{
    ApiError, BiometricOutcome, Biometrics, Call, DisableBiometrics, EnableBiometrics,
    GetBiometrics, Request, SessionState, UnlockBiometrics, decode_args, encode_reply,
};

use super::Demo;

/// The demo's fingerprint unlock as the address asks: `None` hides it.
pub fn starting() -> Option<bool> {
    let search = crate::start::search();
    crate::start::pairs(&search)
        .find(|(key, _value)| *key == "fingerprint")
        .map(|(_key, value)| value == "on")
}

/// Answers `request` if it is a fingerprint call; `None` otherwise.
pub fn answer(demo: &mut Demo, request: &Request) -> Option<Result<Value, ApiError>> {
    let reply = match request.name.as_str() {
        GetBiometrics::NAME => encode_reply::<GetBiometrics>(&Biometrics {
            available: demo.fingerprint.is_some(),
            enabled: demo.fingerprint == Some(true),
        }),
        EnableBiometrics::NAME => enable(demo, request),
        DisableBiometrics::NAME => {
            if demo.fingerprint.is_some() {
                demo.fingerprint = Some(false);
            }
            encode_reply::<DisableBiometrics>(&())
        },
        UnlockBiometrics::NAME => {
            let outcome = if demo.fingerprint == Some(true) {
                BiometricOutcome::Cancelled
            } else {
                BiometricOutcome::Unavailable
            };
            encode_reply::<UnlockBiometrics>(&outcome)
        },
        _ => return None,
    };
    Some(reply)
}

fn enable(demo: &mut Demo, request: &Request) -> Result<Value, ApiError> {
    let call = decode_args::<EnableBiometrics>(request)?;
    if demo.session != SessionState::Unlocked {
        return Err(ApiError::Locked);
    }
    if call.passphrase.is_empty() {
        return Err(ApiError::BadSecret);
    }
    let outcome = if demo.fingerprint.is_some() {
        demo.fingerprint = Some(true);
        BiometricOutcome::Done
    } else {
        BiometricOutcome::Unavailable
    };
    encode_reply::<EnableBiometrics>(&outcome)
}
