//! The vault header `vault.json`: identity, profile and keyslots, in plain JSON.

pub(crate) mod merge;
#[cfg(test)]
mod tests;
pub(crate) mod v3;

use std::time::{SystemTime, UNIX_EPOCH};

use secrecy::SecretString;
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use wa_domain::{Timestamp, VaultId};

use crate::error::VaultError;
use crate::format::Format;
use crate::hex::Hex;
use crate::kdf::KdfParams;
use crate::keys::MasterKey;
use crate::keyslot::{self, Keyslot};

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
    /// Format 3: the vault this key generation replaced.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    predecessor: Option<v3::Predecessor>,
    /// Format 3: every older vault key, wrapped under this one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    previous_keys: Vec<v3::PreviousKey>,
}

#[derive(Deserialize)]
struct FormatProbe {
    format: u32,
    #[serde(default)]
    moved: Option<String>,
}

impl Header {
    /// Parses the bytes of a format 2 `vault.json`, the format of every `v2/` folder.
    ///
    /// # Errors
    /// [`VaultError::Moved`] for the stub of a re-keyed vault, [`VaultError::OldFormat`] or
    /// [`VaultError::NewerFormat`] for another format, [`VaultError::BadHeader`] for
    /// anything malformed.
    pub fn parse(bytes: &[u8]) -> Result<Self, VaultError> {
        Self::parse_in(bytes, Format::V2)
    }

    /// Parses the bytes of a `vault.json` that must be of `format`.
    ///
    /// # Errors
    /// As [`Header::parse`].
    pub fn parse_in(bytes: &[u8], format: Format) -> Result<Self, VaultError> {
        let probe: FormatProbe =
            serde_json::from_slice(bytes).map_err(|_err| VaultError::BadHeader)?;
        if probe.moved.is_some() && probe.format == Format::V3.number() {
            return Err(VaultError::Moved);
        }
        if probe.format != format.number() {
            return Err(if probe.format > format.number() {
                VaultError::NewerFormat
            } else {
                VaultError::OldFormat
            });
        }
        let header: Self = serde_json::from_slice(bytes).map_err(|_err| VaultError::BadHeader)?;
        let extras = header.predecessor.is_some() || !header.previous_keys.is_empty();
        if header.keyslots.is_empty()
            || !header.keyslots.iter().all(Keyslot::is_valid)
            || (header.format() == Format::V2 && extras)
        {
            return Err(VaultError::BadHeader);
        }
        Ok(header)
    }

    /// The format of this vault.
    pub fn format(&self) -> Format {
        Format::from_number(self.format).unwrap_or(Format::V2)
    }

    /// Whether the vault `vault_id` with the key `key_check` tells was re-keyed, once or
    /// more, into this one, as the plain header claims: a device holding it may follow
    /// here. Proven only once unlocked ([`open_previous`](crate::open_previous)).
    pub fn follows(&self, vault_id: VaultId, key_check: [u8; 16]) -> bool {
        self.previous_keys
            .iter()
            .any(|key| key.is(vault_id, key_check))
    }

    /// What tells this vault's key from others, without revealing it.
    pub const fn key_check(&self) -> [u8; 16] {
        self.key_check.0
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
        Self::fresh_in(Format::V2, vault_id, profile, master)
    }

    /// [`Header::fresh`] for a vault of `format`.
    pub(crate) fn fresh_in(
        format: Format,
        vault_id: VaultId,
        profile: Profile,
        master: &MasterKey,
    ) -> Result<Self, VaultError> {
        let created_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| {
                i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX)
            });
        let key_check = Hex(master.key_check_in(format, &vault_id, profile)?);
        Ok(Self {
            format: format.number(),
            vault_id,
            profile,
            created_ms,
            key_check,
            keyslots: Vec::new(),
            predecessor: None,
            previous_keys: Vec::new(),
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

    /// This format 3 header as the successor of `before`, keeping `previous` keys.
    pub(crate) fn succeeding(mut self, before: &Self, previous: Vec<v3::PreviousKey>) -> Self {
        self.predecessor = Some(v3::Predecessor::of(before));
        self.previous_keys = previous;
        self
    }

    /// The older vault keys it keeps.
    pub(crate) fn previous_keys(&self) -> &[v3::PreviousKey] {
        &self.previous_keys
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
        Ok(master.key_check_in(self.format(), &self.vault_id, self.profile)? == self.key_check.0)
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
        hash.update(self.format().label("header-stamp"));
        hash.update(self.vault_id.as_bytes());
        hash.update([self.profile.byte()]);
        hash.update(self.key_check.0);
        hash.update(&slots);
        Ok(hash.finalize().into())
    }

    fn binding(&self) -> Vec<u8> {
        keyslot::binding_in(self.format(), &self.vault_id, self.profile)
    }
}
