//! The vault header `vault.json`: identity, profile and keyslots, in plain JSON.

pub(crate) mod merge;
#[cfg(test)]
mod tests;

use core::cmp::Ordering;
use std::time::{SystemTime, UNIX_EPOCH};

use secrecy::SecretString;
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use wa_domain::{Timestamp, VaultId};

use crate::error::VaultError;
use crate::hex::Hex;
use crate::kdf::KdfParams;
use crate::keys::MasterKey;
use crate::keyslot::{self, Keyslot};

/// The one format this version reads and writes; see ADR 0014 before changing it.
const FORMAT: u32 = 2;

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
    /// [`VaultError::OldFormat`] or [`VaultError::NewerFormat`] for another format,
    /// [`VaultError::BadHeader`] for anything malformed.
    pub fn parse(bytes: &[u8]) -> Result<Self, VaultError> {
        let probe: FormatProbe =
            serde_json::from_slice(bytes).map_err(|_err| VaultError::BadHeader)?;
        match probe.format.cmp(&FORMAT) {
            Ordering::Less => return Err(VaultError::OldFormat),
            Ordering::Greater => return Err(VaultError::NewerFormat),
            Ordering::Equal => {},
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
        let key_check = Hex(master.key_check(&vault_id, profile)?);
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

    /// Whether `master` and the profile are this vault's, according to the key check.
    pub(crate) fn accepts(&self, master: &MasterKey) -> Result<bool, VaultError> {
        Ok(master.key_check(&self.vault_id, self.profile)? == self.key_check.0)
    }

    /// The pretty-printed JSON written to `vault.json`.
    pub(crate) fn to_json(&self) -> Result<Vec<u8>, VaultError> {
        let mut json = serde_json::to_vec_pretty(self).map_err(|_err| VaultError::BadHeader)?;
        json.push(b'\n');
        Ok(json)
    }

    /// SHA-256 of the vault id, profile, key check and every keyslot: it changes with any
    /// new passphrase, recovery or vault key, and binds device slots to this header.
    pub(crate) fn stamp(&self) -> Result<[u8; 32], VaultError> {
        let slots = serde_json::to_vec(&self.keyslots).map_err(|_err| VaultError::BadHeader)?;
        let mut hash = Sha256::new();
        hash.update(b"writer-aid/v2/header-stamp");
        hash.update(self.vault_id.as_bytes());
        hash.update([self.profile.byte()]);
        hash.update(self.key_check.0);
        hash.update(&slots);
        Ok(hash.finalize().into())
    }

    fn binding(&self) -> Vec<u8> {
        keyslot::binding(&self.vault_id, self.profile)
    }
}
