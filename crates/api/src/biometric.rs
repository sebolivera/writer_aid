//! Fingerprint unlock (Android): a device slot behind the Keystore. Handled by the app shell.
//!
//! The passphrase always still unlocks. Desktop builds answer `available: false`.

use serde::{Deserialize, Serialize};

use crate::Call;

/// Asks whether fingerprint unlock can be used and is on ([`Biometrics`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GetBiometrics;

/// Fingerprint unlock on this device.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Biometrics {
    /// This device has a strong biometric enrolled and a Keystore to hold the key.
    pub available: bool,
    /// It is on, and still fits the vault's passphrase.
    pub enabled: bool,
}

impl Call for GetBiometrics {
    const NAME: &'static str = "biometric.status";
    type Reply = Biometrics;
}

/// How a fingerprint prompt ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BiometricOutcome {
    /// Done: unlocked, or turned on.
    Done,
    /// The writer closed the prompt.
    Cancelled,
    /// Too many tries, no fingerprint enrolled, or no hardware: use the passphrase.
    Unavailable,
    /// The slot no longer fits (new passphrase, recovery, new fingerprints): it was
    /// removed, so the passphrase is needed and fingerprint unlock can be turned on again.
    Retired,
}

/// Turns fingerprint unlock on; the vault must be unlocked and the passphrase typed again.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnableBiometrics {
    /// The vault's passphrase, checked before anything is stored.
    pub passphrase: String,
}

impl Call for EnableBiometrics {
    const NAME: &'static str = "biometric.enable";
    type Reply = BiometricOutcome;
}

/// Turns fingerprint unlock off and deletes its key.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DisableBiometrics;

impl Call for DisableBiometrics {
    const NAME: &'static str = "biometric.disable";
    type Reply = ();
}

/// Unlocks with the fingerprint.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnlockBiometrics;

impl Call for UnlockBiometrics {
    const NAME: &'static str = "biometric.unlock";
    type Reply = BiometricOutcome;
}

#[cfg(test)]
mod tests {
    use super::{BiometricOutcome, Biometrics};

    #[test]
    fn outcomes_are_snake_case() {
        let outcome = serde_json::to_string(&BiometricOutcome::Retired).unwrap();
        assert_eq!(outcome, "\"retired\"");
        let status = Biometrics {
            available: true,
            enabled: false,
        };
        let json = serde_json::to_string(&status).unwrap();
        assert_eq!(json, r#"{"available":true,"enabled":false}"#);
    }
}
