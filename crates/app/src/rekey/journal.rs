//! The journal of a re-key, `v3/local/rekey.json`, and its stage `v3/local/rekey/`.
//!
//! It holds no key: until the switch the new vault opens only with the new passphrase,
//! and after it the new words come from the new vault.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use wa_domain::VaultId;
use wa_vault::{Format, fsx};

use crate::error::AppError;
use crate::paths::Paths;

/// How far a re-key got.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Journal {
    /// The new vault.
    pub(super) vault_id: VaultId,
    /// Files to send.
    pub(super) total: u32,
    /// The header switch was sent: the place may name the new vault, so the re-key can
    /// only go on.
    #[serde(default)]
    pub(super) switching: bool,
    /// The new vault is in use; its words wait to be confirmed.
    #[serde(default)]
    pub(super) words: bool,
}

fn file(paths: &Paths) -> PathBuf {
    paths.of(Format::V3).local().join("rekey.json")
}

/// The folder the new vault is staged in.
pub(super) fn stage(paths: &Paths) -> PathBuf {
    paths.of(Format::V3).local().join("rekey")
}

/// The journal, if a re-key is under way; a damaged one counts as none.
pub(super) fn load(paths: &Paths) -> Option<Journal> {
    let bytes = fsx::read_optional(&file(paths)).ok()??;
    serde_json::from_slice(&bytes).ok()
}

/// Writes the journal.
pub(super) fn save(paths: &Paths, journal: &Journal) -> Result<(), AppError> {
    let bytes = serde_json::to_vec(journal).map_err(|_err| AppError::Malformed)?;
    fsx::write_atomic(&file(paths), &bytes)?;
    Ok(())
}

/// Ends the re-key: no journal left.
pub(super) fn remove(paths: &Paths) -> Result<(), AppError> {
    fsx::remove_optional(&file(paths))?;
    Ok(())
}

/// Removes the stage, if any.
pub(super) fn drop_stage(paths: &Paths) -> Result<(), AppError> {
    match std::fs::remove_dir_all(stage(paths)) {
        Err(err) if err.kind() != std::io::ErrorKind::NotFound => Err(err.into()),
        _gone => Ok(()),
    }
}
