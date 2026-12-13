//! Fingerprint unlock with a fake key store: XOR with a fixed pad stands in for the Keystore.

use wa_api::{
    BiometricOutcome, EnableBiometrics, LockVault, RecoverVault, SessionState, UnlockVault,
};
use wa_vault::{DeviceSecret, KdfParams, SecretString, Vault, Zeroizing};

use super::{Refusal, enable, enabled, unlock};
use crate::tests::{Device, PASSPHRASE};

const PAD: u8 = 0x5A;

fn xor(bytes: &[u8]) -> Vec<u8> {
    bytes.iter().map(|byte| byte ^ PAD).collect()
}

/// Refuses an all-zero secret, as a Keystore without a key would.
fn wrap(secret: &DeviceSecret) -> Result<Vec<u8>, Refusal> {
    if secret.as_bytes() == &[0; 32] {
        return Err(Refusal::Unavailable);
    }
    Ok(xor(secret.as_bytes()))
}

/// Refuses nothing to unwrap.
fn unwrap(wrapped: &[u8]) -> Result<Zeroizing<Vec<u8>>, Refusal> {
    if wrapped.is_empty() {
        return Err(Refusal::Unavailable);
    }
    Ok(Zeroizing::new(xor(wrapped)))
}

fn turn_on(device: &Device) -> Result<BiometricOutcome, crate::error::AppError> {
    let call = EnableBiometrics {
        passphrase: PASSPHRASE.to_owned(),
    };
    enable(&device.manager, call, wrap)
}

fn turned_on() -> (Device, Vec<String>) {
    let (device, words) = Device::created();
    assert_eq!(turn_on(&device).unwrap(), BiometricOutcome::Done);
    assert!(enabled(&device.manager.paths), "on");
    device.ask(&LockVault).unwrap();
    (device, words)
}

#[test]
fn the_fingerprint_unlocks_and_the_file_holds_no_key() {
    let (device, _words) = turned_on();
    let file = std::fs::read(device.manager.paths.biometric()).unwrap();
    let text = String::from_utf8(file).unwrap();
    assert!(text.contains("\"wrapped\""), "{text}");
    assert_eq!(
        unlock(&device.manager, unwrap).unwrap(),
        BiometricOutcome::Done
    );
    assert_eq!(device.state(), SessionState::Unlocked, "open");
}

#[test]
fn turning_it_on_needs_the_passphrase_and_an_open_vault() {
    let (device, _words) = Device::created();
    let wrong = EnableBiometrics {
        passphrase: "not the passphrase at all".to_owned(),
    };
    assert!(
        enable(&device.manager, wrong, wrap).is_err(),
        "wrong passphrase"
    );
    assert!(!enabled(&device.manager.paths), "nothing saved");
    device.ask(&LockVault).unwrap();
    assert!(turn_on(&device).is_err(), "locked");
    assert!(!device.manager.paths.biometric().exists(), "nothing saved");
}

#[test]
fn a_refusal_falls_back_to_the_passphrase() {
    let (device, _words) = turned_on();
    let cancelled = unlock(&device.manager, |_wrapped| Err(Refusal::Cancelled)).unwrap();
    assert_eq!(cancelled, BiometricOutcome::Cancelled, "closed");
    let locked_out = unlock(&device.manager, |_wrapped| Err(Refusal::Unavailable)).unwrap();
    assert_eq!(locked_out, BiometricOutcome::Unavailable, "lockout");
    assert!(enabled(&device.manager.paths), "kept for next time");
    let enrolled = unlock(&device.manager, |_wrapped| Err(Refusal::Invalidated)).unwrap();
    assert_eq!(enrolled, BiometricOutcome::Retired, "new fingerprints");
    assert!(!device.manager.paths.biometric().exists(), "removed");
    assert_eq!(device.state(), SessionState::Locked, "still locked");
    let passphrase = UnlockVault {
        passphrase: PASSPHRASE.to_owned(),
    };
    device.ask(&passphrase).unwrap();
    assert_eq!(device.state(), SessionState::Unlocked, "passphrase works");
}

#[test]
fn a_recovery_retires_the_slot() {
    let (device, words) = turned_on();
    let recover = RecoverVault {
        phrase: words,
        new_passphrase: "a brand new synthetic passphrase".to_owned(),
    };
    device.ask(&recover).unwrap();
    device.ask(&LockVault).unwrap();
    assert!(!enabled(&device.manager.paths), "off");
    assert_eq!(
        unlock(&device.manager, unwrap).unwrap(),
        BiometricOutcome::Unavailable,
        "no slot left"
    );
}

#[test]
fn a_new_passphrase_from_elsewhere_retires_the_slot_before_any_prompt() {
    let (device, _words) = turned_on();
    let old = SecretString::from(PASSPHRASE);
    let mut vault = Vault::unlock(&device.vault_dir(), &old).unwrap();
    let new = SecretString::from("another synthetic passphrase");
    vault
        .change_passphrase(&new, KdfParams::fast_insecure())
        .unwrap();
    assert!(!enabled(&device.manager.paths), "stale");
    let outcome = unlock(&device.manager, |_wrapped| Err(Refusal::Unavailable));
    assert_eq!(
        outcome.unwrap(),
        BiometricOutcome::Retired,
        "refused before the prompt"
    );
    assert!(!device.manager.paths.biometric().exists(), "removed");
}

#[test]
fn plugin_codes_name_the_refusal() {
    let code = |text: &str| serde_json::from_value::<Refusal>(text.into()).ok();
    assert_eq!(code("cancelled"), Some(Refusal::Cancelled));
    assert_eq!(code("unavailable"), Some(Refusal::Unavailable));
    assert_eq!(code("invalidated"), Some(Refusal::Invalidated));
    assert_eq!(code("other"), None, "unknown codes");
}

#[test]
fn a_wrong_secret_retires_the_slot() {
    let (device, _words) = turned_on();
    let bad = unlock(&device.manager, |_wrapped| Ok(Zeroizing::new(vec![7; 32]))).unwrap();
    assert_eq!(bad, BiometricOutcome::Retired, "wrong secret");
    assert_eq!(device.state(), SessionState::Locked, "still locked");
}

#[test]
fn a_rekey_and_a_passphrase_change_turn_the_fingerprint_off() {
    let (device, _words) = turned_on();
    let new = "synthetic passphrase after the re-key";
    device
        .ask(&wa_api::StartRekey {
            current: PASSPHRASE.to_owned(),
            new: new.to_owned(),
        })
        .unwrap();
    assert!(!enabled(&device.manager.paths), "off after the re-key");
    let format_2 = device.manager.paths.of(wa_vault::Format::V2);
    assert!(!enabled(&format_2), "and for the old copy");
    let call = EnableBiometrics {
        passphrase: new.to_owned(),
    };
    enable(&device.manager, call, wrap).unwrap();
    assert!(enabled(&device.manager.paths), "on again");
    device
        .ask(&wa_api::ChangePassphrase {
            current: new.to_owned(),
            new: "another synthetic passphrase, changed".to_owned(),
        })
        .unwrap();
    assert!(!enabled(&device.manager.paths), "off after a change");
}
