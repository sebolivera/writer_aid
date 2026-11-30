//! Small JSON files in `local/`, written atomically, and this device's identity.

use std::path::Path;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use wa_domain::DeviceId;
use wa_vault::fsx;

use crate::error::AppError;

/// Reads a JSON file; `None` if it does not exist.
pub(crate) fn read_json<T: DeserializeOwned>(path: &Path) -> Result<Option<T>, AppError> {
    let Some(bytes) = fsx::read_optional(path)? else {
        return Ok(None);
    };
    serde_json::from_slice(&bytes)
        .map(Some)
        .map_err(|_err| AppError::Malformed)
}

/// Reads a JSON file, or the default when it is missing or unreadable (logged).
pub(crate) fn read_or_default<T: DeserializeOwned + Default>(path: &Path, what: &str) -> T {
    match read_json(path) {
        Ok(found) => found.unwrap_or_default(),
        Err(err) => {
            log::warn!("{what} unreadable, using defaults: {err}");
            T::default()
        },
    }
}

/// Writes `value` as JSON, atomically.
pub(crate) fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<(), AppError> {
    let bytes = serde_json::to_vec_pretty(value).map_err(|_err| AppError::Malformed)?;
    fsx::write_atomic(path, &bytes)?;
    Ok(())
}

/// This installation: a random id made once, and a display name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct DeviceInfo {
    /// Names this device's state file in the vault.
    pub(crate) id: DeviceId,
    /// Shown in stats and the session status.
    pub(crate) name: String,
}

impl DeviceInfo {
    /// Reads `device.json`, creating it with a fresh id on first start.
    pub(crate) fn load_or_create(path: &Path) -> Result<Self, AppError> {
        match read_json::<Self>(path) {
            Ok(Some(device)) => return Ok(device),
            Ok(None) => {},
            Err(err) => log::warn!("device file unreadable, starting as a new device: {err}"),
        }
        let id =
            DeviceId::random().map_err(|_err| AppError::unsupported("no randomness available"))?;
        let device = Self {
            id,
            name: default_name().to_owned(),
        };
        write_json(path, &device)?;
        Ok(device)
    }
}

/// "Phone" on Android, "Desktop" elsewhere.
const fn default_name() -> &'static str {
    if cfg!(mobile) { "Phone" } else { "Desktop" }
}
