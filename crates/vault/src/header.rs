//! The vault header `vault.json`: identity, profile and keyslots, in plain JSON.

#[cfg(test)]
mod tests;

use std::time::{SystemTime, UNIX_EPOCH};

use secrecy::SecretString;
use serde::{Deserialize, Serialize};
use wa_domain::{Timestamp, VaultId};

use crate::error::VaultError;
use crate::hex::Hex;
use crate::kdf::KdfParams;
use crate::keys::MasterKey;
use crate::keyslot::{self, Keyslot};

const FORMAT: u32 = 1;

/// Largest `vault.json` accepted from disk.
pub(crate) const MAX_HEADER_LEN: usize = 64 << 10;

/// Whether a vault holds real writing or synthetic data: the dev-vault fence.
///
/// Debug builds of the app must refuse to open anything but [`Profile::Synthetic`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Profile {
    /// The writer's real work.
    Real,
    /// Generated data for development, demos and tests.
    Synthetic,
}

impl Profile {
    /// The byte bound into every keyslot.
    pub(crate) const fn byte(self) -> u8 {
        match self {
            Self::Real => 1,
            Self::Synthetic => 2,
        }
    }
}

/// The plain header of a vault: which vault it is, what it holds, and how to unlock it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Header {
    format: u32,
    vault_id: VaultId,
    profile: Profile,
    created_ms: i64,
    key_check: Hex<16>,
    keyslots: Vec<Keyslot>,
}

#[derive(Deserialize)]
struct FormatProbe {
    format: u32,
}

impl Header {
    /// Parses the bytes of `vault.json`.
    ///
    /// # Errors
    /// [`VaultError::UnsupportedFormat`] for another format version,
    /// [`VaultError::BadHeader`] for anything malformed.
    pub fn parse(bytes: &[u8]) -> Result<Self, VaultError> {
        let probe: FormatProbe =
            serde_json::from_slice(bytes).map_err(|_err| VaultError::BadHeader)?;
        if probe.format != FORMAT {
            return Err(VaultError::UnsupportedFormat);
        }
        let header: Self = serde_json::from_slice(bytes).map_err(|_err| VaultError::BadHeader)?;
        if header.keyslots.is_empty() || !header.keyslots.iter().all(Keyslot::is_valid) {
            return Err(VaultError::BadHeader);
        }
        Ok(header)
    }

    /// The vault's id.
    pub const fn vault_id(&self) -> VaultId {
        self.vault_id
    }

    /// Real writing or synthetic data.
    pub const fn profile(&self) -> Profile {
        self.profile
    }

    /// Whether this header was made by a development build: marked synthetic, and every
    /// keyslot below the cost floor that real vaults must meet.
    ///
    /// The profile is plain JSON, not bound to the vault key, so this is a consistency
    /// check for the dev-vault fence, not proof.
    pub fn looks_synthetic(&self) -> bool {
        self.profile == Profile::Synthetic
            && self.keyslots.iter().all(|slot| !slot.costs().meets_floor())
    }

    /// When the vault was created.
    pub const fn created(&self) -> Timestamp {
        Timestamp::from_millis(self.created_ms)
    }

    /// A header for a new or rebuilt vault, still without keyslots.
    pub(crate) fn fresh(
        vault_id: VaultId,
        profile: Profile,
        master: &MasterKey,
    ) -> Result<Self, VaultError> {
        let created_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| {
                i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX)
            });
        let key_check = Hex(master.key_check(&vault_id)?);
        Ok(Self {
            format: FORMAT,
            vault_id,
            profile,
            created_ms,
            key_check,
            keyslots: Vec::new(),
        })
    }

    /// This header with one passphrase keyslot replacing all others.
    pub(crate) fn with_passphrase(
        &self,
        master: &MasterKey,
        passphrase: &SecretString,
        kdf: KdfParams,
    ) -> Result<Self, VaultError> {
        kdf.check(self.profile)?;
        let slot = Keyslot::wrap(master, passphrase, kdf, &self.binding())?;
        let mut header = self.clone();
        header.keyslots = vec![slot];
        Ok(header)
    }

    /// Unwraps the vault key with a passphrase and confirms it against the key check.
    pub(crate) fn unlock(&self, passphrase: &SecretString) -> Result<MasterKey, VaultError> {
        for slot in &self.keyslots {
            let result = slot.unlock(passphrase, &self.binding());
            if matches!(result, Err(VaultError::BadSecret)) {
                continue;
            }
            let master = result?;
            return if self.accepts(&master)? {
                Ok(master)
            } else {
                Err(VaultError::BadHeader)
            };
        }
        Err(VaultError::BadSecret)
    }

    /// Whether `master` is this vault's key, according to the key check.
    pub(crate) fn accepts(&self, master: &MasterKey) -> Result<bool, VaultError> {
        Ok(master.key_check(&self.vault_id)? == self.key_check.0)
    }

    /// The pretty-printed JSON written to `vault.json`.
    pub(crate) fn to_json(&self) -> Result<Vec<u8>, VaultError> {
        let mut json = serde_json::to_vec_pretty(self).map_err(|_err| VaultError::BadHeader)?;
        json.push(b'\n');
        Ok(json)
    }

    fn binding(&self) -> Vec<u8> {
        keyslot::binding(&self.vault_id, self.profile)
    }
}
