//! Fingerprint unlock without Tauri (ADR 0023): the slot file `local/biometric.json` and
//! the flows around the hardware key store, which the shell passes in as closures.
//!
//! The file holds the vault key sealed under a device secret, and that secret wrapped by
//! the Keystore key: neither opens anything without the fingerprint. It never syncs.

pub(crate) mod hex;
#[cfg(test)]
mod tests;

use secrecy::SecretString;
use serde::{Deserialize, Serialize};
use wa_api::{ApiError, BiometricOutcome, EnableBiometrics};
use wa_vault::{DeviceSecret, Vault, VaultError, Zeroizing, fsx};

use crate::error::AppError;
use crate::paths::Paths;
use crate::session::{self, SessionManager};

/// Why the key store gave no key: the codes `KeystorePlugin.kt` rejects with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Refusal {
    /// The writer closed the prompt.
    Cancelled,
    /// Lockout, no fingerprint enrolled, no hardware, or any other failure.
    Unavailable,
    /// New fingerprints were enrolled: Android deleted the key's use for good.
    Invalidated,
}

/// `local/biometric.json`, all hex: nothing in it opens the vault without the Keystore key.
#[derive(Serialize, Deserialize)]
struct SlotFile {
    /// The header stamp the slot is bound to.
    stamp: String,
    /// The vault key sealed under the device secret.
    sealed: String,
    /// The device secret wrapped by the Keystore key.
    wrapped: String,
}

/// Whether a slot exists and still fits the vault's header.
pub(crate) fn enabled(paths: &Paths) -> bool {
    let Ok(Some(slot)) = read(paths) else {
        return false;
    };
    wa_vault::header_stamp(&paths.vault()).is_ok_and(|stamp| hex::encode(&stamp) == slot.stamp)
}

/// `biometric.enable`: checks the passphrase against the open vault, has `wrap` seal a
/// fresh device secret behind the fingerprint, then saves the slot.
pub(crate) fn enable(
    manager: &SessionManager,
    call: EnableBiometrics,
    wrap: impl FnOnce(&DeviceSecret) -> Result<Vec<u8>, Refusal>,
) -> Result<BiometricOutcome, AppError> {
    let open = manager
        .lock()
        .session
        .unlocked_mut()
        .map(|unlocked| unlocked.vault().vault_id())
        .ok_or(ApiError::Locked)?;
    let vault = Vault::unlock(&manager.paths.vault(), &SecretString::from(call.passphrase))?;
    if vault.vault_id() != open {
        return Err(AppError::invalid("the vault changed: unlock it again"));
    }
    let slot = wa_vault::device_slot(&vault)?;
    drop(vault);
    let wrapped = match wrap(&slot.secret) {
        Ok(wrapped) => wrapped,
        Err(refusal) => return Ok(outcome(refusal)),
    };
    let file = SlotFile {
        stamp: hex::encode(&slot.stamp),
        sealed: hex::encode(&slot.sealed),
        wrapped: hex::encode(&wrapped),
    };
    let bytes = serde_json::to_vec(&file).map_err(|_err| AppError::Malformed)?;
    fsx::write_private(&manager.paths.biometric(), &bytes)?;
    log::info!("fingerprint unlock turned on");
    Ok(BiometricOutcome::Done)
}

/// `biometric.unlock`: refuses a slot the header no longer fits before any prompt, then
/// opens the vault with what `unwrap` gives back. A slot that fails is removed (`Retired`).
pub(crate) fn unlock(
    manager: &SessionManager,
    unwrap: impl FnOnce(&[u8]) -> Result<Zeroizing<Vec<u8>>, Refusal>,
) -> Result<BiometricOutcome, AppError> {
    if manager.lock().session.unlocked_mut().is_some() {
        return Ok(BiometricOutcome::Done);
    }
    let paths = &manager.paths;
    let dir = paths.vault();
    manager.fence.check(Vault::read_header(&dir)?.profile())?;
    let Some(slot) = read(paths)? else {
        return Ok(BiometricOutcome::Unavailable);
    };
    if hex::encode(&wa_vault::header_stamp(&dir)?) != slot.stamp {
        return retire(paths, "the passphrase changed");
    }
    let secret = match unwrap(&hex::decode(&slot.wrapped)?) {
        Ok(bytes) => DeviceSecret::from_bytes(&bytes)?,
        Err(Refusal::Invalidated) => return retire(paths, "new fingerprints were enrolled"),
        Err(refusal) => return Ok(outcome(refusal)),
    };
    match wa_vault::unlock_with_device(&dir, &secret, &hex::decode(&slot.sealed)?) {
        Ok(vault) => {
            session::open_vault(manager, vault)?;
            Ok(BiometricOutcome::Done)
        },
        Err(VaultError::BadSecret) => retire(paths, "the slot does not fit"),
        Err(other) => Err(other.into()),
    }
}

/// `biometric.disable`, a recovery, or a slot that stopped fitting: deletes the file.
pub(crate) fn remove(paths: &Paths) -> Result<(), AppError> {
    fsx::remove_optional(&paths.biometric())?;
    Ok(())
}

fn retire(paths: &Paths, why: &str) -> Result<BiometricOutcome, AppError> {
    remove(paths)?;
    log::info!("fingerprint unlock turned off: {why}");
    Ok(BiometricOutcome::Retired)
}

fn read(paths: &Paths) -> Result<Option<SlotFile>, AppError> {
    crate::files::read_json(&paths.biometric())
}

const fn outcome(refusal: Refusal) -> BiometricOutcome {
    match refusal {
        Refusal::Cancelled => BiometricOutcome::Cancelled,
        Refusal::Unavailable => BiometricOutcome::Unavailable,
        Refusal::Invalidated => BiometricOutcome::Retired,
    }
}
