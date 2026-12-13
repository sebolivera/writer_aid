//! What a format 3 header adds: the vault it replaced, the older keys, and the stub left
//! in a vault that moved ([ADR 0020](../../../../docs/adr/0020-passphrase-change-and-rekey.md)).

use chacha20poly1305::Tag;
use chacha20poly1305::aead::AeadInOut as _;
use serde::{Deserialize, Serialize};
use wa_domain::VaultId;
use zeroize::Zeroizing;

use super::Header;
use crate::error::VaultError;
use crate::format::Format;
use crate::hex::Hex;
use crate::keys::{self, KEY_LEN, MasterKey};

const WRAPPED_LEN: usize = KEY_LEN + 16;

/// `header`, a new format 3 header, as the successor of `before`, keeping `previous` keys.
pub(crate) fn succeeding(
    mut header: Header,
    before: &Header,
    previous: Vec<PreviousKey>,
) -> Header {
    header.predecessor = Some(Predecessor::of(before));
    header.previous_keys = previous;
    header
}

/// The older vault keys `header` keeps.
pub(crate) fn previous_keys(header: &Header) -> &[PreviousKey] {
    &header.previous_keys
}

/// The vault a re-key replaced: who a stale device was.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Predecessor {
    vault_id: VaultId,
    key_check: Hex<16>,
}

impl Predecessor {
    /// The predecessor `header` names.
    pub(crate) const fn of(header: &Header) -> Self {
        Self {
            vault_id: header.vault_id,
            key_check: header.key_check,
        }
    }
}

/// An older vault key, wrapped under the current one, to read a stale device's writes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PreviousKey {
    format: u32,
    vault_id: VaultId,
    key_check: Hex<16>,
    nonce: Hex<24>,
    wrapped_key: Hex<WRAPPED_LEN>,
}

impl PreviousKey {
    /// `old`, the vault key of the header `before`, wrapped under `current` of `header`.
    pub(crate) fn wrap(
        current: &MasterKey,
        header: &Header,
        before: &Header,
        old: &MasterKey,
    ) -> Result<Self, VaultError> {
        let nonce = keys::random_bytes::<24>()?;
        let mut wrapped = Zeroizing::new([0_u8; WRAPPED_LEN]);
        let (key, tag_out) = wrapped
            .split_first_chunk_mut::<KEY_LEN>()
            .ok_or(VaultError::Kdf)?;
        key.copy_from_slice(old.as_bytes());
        let mut previous = Self {
            format: before.format,
            vault_id: before.vault_id,
            key_check: before.key_check,
            nonce: Hex(nonce),
            wrapped_key: Hex([0; WRAPPED_LEN]),
        };
        let wrap_key = current.previous_wrap_key(&header.vault_id, header.profile)?;
        let tag = keys::cipher(&wrap_key)
            .encrypt_inout_detached((&nonce).into(), &previous.aad(), key.as_mut_slice().into())
            .map_err(|_err| VaultError::Kdf)?;
        tag_out.copy_from_slice(&tag);
        previous.wrapped_key = Hex(*wrapped);
        Ok(previous)
    }

    /// The older key, checked against its key check, and the header it had (no keyslots).
    pub(crate) fn unwrap(
        &self,
        current: &MasterKey,
        header: &Header,
    ) -> Result<(MasterKey, Header), VaultError> {
        let format = Format::from_number(self.format).ok_or(VaultError::BadHeader)?;
        let wrap_key = current.previous_wrap_key(&header.vault_id, header.profile)?;
        let mut buffer = Zeroizing::new(self.wrapped_key.0);
        let (key, tag) = buffer
            .split_first_chunk_mut::<KEY_LEN>()
            .ok_or(VaultError::BadHeader)?;
        let tag = <&Tag>::try_from(&*tag).map_err(|_err| VaultError::BadHeader)?;
        keys::cipher(&wrap_key)
            .decrypt_inout_detached(
                (&self.nonce.0).into(),
                &self.aad(),
                key.as_mut_slice().into(),
                tag,
            )
            .map_err(|_err| VaultError::BadHeader)?;
        let old = MasterKey::from_bytes(key);
        let mut before = Header::fresh_in(format, self.vault_id, header.profile, &old)?;
        before.created_ms = header.created_ms;
        if before.key_check != self.key_check {
            return Err(VaultError::BadHeader);
        }
        Ok((old, before))
    }

    /// The vault this key opened.
    pub(crate) const fn vault_id(&self) -> VaultId {
        self.vault_id
    }

    /// Whether it is the key of the vault `vault_id` with the key `key_check` tells.
    pub(crate) fn is(&self, vault_id: VaultId, key_check: [u8; 16]) -> bool {
        self.vault_id == vault_id && self.key_check.0 == key_check
    }

    fn aad(&self) -> Vec<u8> {
        let mut aad = Format::V3.label("previous-key");
        aad.extend_from_slice(&self.format.to_le_bytes());
        aad.extend_from_slice(self.vault_id.as_bytes());
        aad.extend_from_slice(&self.key_check.0);
        aad
    }
}

/// What stays in `vault.json` of a vault that was re-keyed: older builds refuse format 3
/// before writing anything, and newer ones learn where it went.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Moved {
    format: u32,
    #[serde(rename = "moved")]
    folder: String,
    vault_id: VaultId,
    key_check: Hex<16>,
}

impl Moved {
    /// The stub of the vault `header` describes.
    pub(crate) fn of(header: &Header) -> Self {
        Self {
            format: Format::V3.number(),
            folder: "v3".to_owned(),
            vault_id: header.vault_id,
            key_check: header.key_check,
        }
    }

    /// Parses a stub; `None` for anything else, a real header included.
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        let stub: Self = serde_json::from_slice(bytes).ok()?;
        (stub.format == Format::V3.number() && stub.folder == "v3").then_some(stub)
    }

    /// The pretty-printed JSON of the stub.
    ///
    /// # Errors
    /// [`VaultError::BadHeader`] if it cannot be serialized.
    pub fn to_json(&self) -> Result<Vec<u8>, VaultError> {
        let mut json = serde_json::to_vec_pretty(self).map_err(|_err| VaultError::BadHeader)?;
        json.push(b'\n');
        Ok(json)
    }

    /// Whether `header`, a format 3 header, is where this vault moved to.
    pub fn leads_to(&self, header: &Header) -> bool {
        header.follows(self.vault_id, self.key_check.0)
    }

    /// The id of the vault that moved.
    pub const fn vault_id(&self) -> VaultId {
        self.vault_id
    }
}
