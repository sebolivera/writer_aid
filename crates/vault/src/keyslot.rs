//! Passphrase keyslots: the vault key wrapped under an Argon2id key-encryption key.

use chacha20poly1305::Tag;
use chacha20poly1305::aead::AeadInOut as _;
use secrecy::{ExposeSecret as _, SecretString};
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use wa_domain::VaultId;
use zeroize::Zeroizing;

use crate::error::VaultError;
use crate::format::Format;
use crate::header::Profile;
use crate::hex::Hex;
use crate::kdf::KdfParams;
use crate::keys::{self, KEY_LEN, MasterKey};

const ARGON2_VERSION: u32 = 19;
const WRAPPED_LEN: usize = KEY_LEN + 16;

/// One way to unlock the vault, as stored in `vault.json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Keyslot {
    #[serde(rename = "type")]
    slot_type: SlotType,
    kdf: KdfJson,
    nonce: Hex<24>,
    wrapped_key: Hex<WRAPPED_LEN>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum SlotType {
    Passphrase,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum KdfAlgorithm {
    Argon2id,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct KdfJson {
    algorithm: KdfAlgorithm,
    version: u32,
    memory_kib: u32,
    iterations: u32,
    lanes: u32,
    salt: Hex<16>,
}

impl KdfJson {
    const fn params(&self) -> KdfParams {
        KdfParams {
            memory_kib: self.memory_kib,
            iterations: self.iterations,
            lanes: self.lanes,
        }
    }
}

impl Keyslot {
    /// Wraps `master` under `passphrase`, bound to the vault through `binding`.
    pub(crate) fn wrap(
        master: &MasterKey,
        passphrase: &SecretString,
        kdf: KdfParams,
        binding: &[u8],
    ) -> Result<Self, VaultError> {
        let salt = keys::random_bytes::<16>()?;
        let nonce = keys::random_bytes::<24>()?;
        Self::wrap_with(master, passphrase, kdf, binding, (salt, nonce))
    }

    /// [`Keyslot::wrap`] with a chosen salt and nonce, for test vectors.
    pub(crate) fn wrap_with(
        master: &MasterKey,
        passphrase: &SecretString,
        kdf: KdfParams,
        binding: &[u8],
        (salt, nonce): ([u8; 16], [u8; 24]),
    ) -> Result<Self, VaultError> {
        let kek = kdf.derive(passphrase.expose_secret().as_bytes(), &salt)?;
        let mut wrapped = Zeroizing::new([0_u8; WRAPPED_LEN]);
        let (key, tag_out) = wrapped
            .split_first_chunk_mut::<KEY_LEN>()
            .ok_or(VaultError::Kdf)?;
        key.copy_from_slice(master.as_bytes());
        let tag = keys::cipher(&kek)
            .encrypt_inout_detached((&nonce).into(), binding, key.as_mut_slice().into())
            .map_err(|_err| VaultError::Kdf)?;
        tag_out.copy_from_slice(&tag);
        let kdf = KdfJson {
            algorithm: KdfAlgorithm::Argon2id,
            version: ARGON2_VERSION,
            memory_kib: kdf.memory_kib,
            iterations: kdf.iterations,
            lanes: kdf.lanes,
            salt: Hex(salt),
        };
        Ok(Self {
            slot_type: SlotType::Passphrase,
            kdf,
            nonce: Hex(nonce),
            wrapped_key: Hex(*wrapped),
        })
    }

    /// Unwraps the vault key; [`VaultError::BadSecret`] if passphrase or binding differ.
    pub(crate) fn unlock(
        &self,
        passphrase: &SecretString,
        binding: &[u8],
    ) -> Result<MasterKey, VaultError> {
        let kek = self
            .kdf
            .params()
            .derive(passphrase.expose_secret().as_bytes(), &self.kdf.salt.0)?;
        let mut buffer = Zeroizing::new(self.wrapped_key.0);
        let (key, tag) = buffer
            .split_first_chunk_mut::<KEY_LEN>()
            .ok_or(VaultError::BadSecret)?;
        let tag = <&Tag>::try_from(&*tag).map_err(|_err| VaultError::BadSecret)?;
        keys::cipher(&kek)
            .decrypt_inout_detached(
                (&self.nonce.0).into(),
                binding,
                key.as_mut_slice().into(),
                tag,
            )
            .map_err(|_err| VaultError::BadSecret)?;
        Ok(MasterKey::from_bytes(key))
    }

    /// Whether the slot names a known KDF with costs in range.
    /// Its id in `retired`: the first 16 bytes of SHA-256(nonce ‖ wrapped key).
    pub(crate) fn id(&self) -> [u8; 16] {
        let mut hash = Sha256::new();
        hash.update(self.nonce.0);
        hash.update(self.wrapped_key.0);
        let digest: [u8; 32] = hash.finalize().into();
        let mut id = [0_u8; 16];
        id.copy_from_slice(&digest[..16]);
        id
    }

    pub(crate) const fn is_valid(&self) -> bool {
        self.kdf.version == ARGON2_VERSION && self.kdf.params().is_sane()
    }
}

/// The keyslot AAD: prefix, vault id and profile byte, so flipping the profile breaks unlock.
#[cfg(test)]
pub(crate) fn binding(vault: &VaultId, profile: Profile) -> Vec<u8> {
    binding_in(Format::V2, vault, profile)
}

/// The keyslot AAD of a vault of `format`.
pub(crate) fn binding_in(format: Format, vault: &VaultId, profile: Profile) -> Vec<u8> {
    let mut aad = format.label("keyslot");
    aad.reserve(17);
    aad.extend_from_slice(vault.as_bytes());
    aad.push(profile.byte());
    aad
}

#[cfg(test)]
mod tests {
    use secrecy::SecretString;
    use wa_domain::VaultId;

    use super::{Keyslot, binding};
    use crate::error::VaultError;
    use crate::header::Profile;
    use crate::kdf::KdfParams;
    use crate::keys::MasterKey;

    #[test]
    fn wraps_and_unwraps() {
        let master = MasterKey::from_bytes(&[9; 32]);
        let vault = VaultId::from_bytes([3; 16]);
        let aad = binding(&vault, Profile::Synthetic);
        let pass = SecretString::from("tiny lamp under the stairs");
        let slot = Keyslot::wrap(&master, &pass, KdfParams::fast_insecure(), &aad).unwrap();
        assert!(slot.is_valid(), "fresh slot is valid");
        assert_eq!(
            slot.unlock(&pass, &aad).unwrap().as_bytes(),
            &[9; 32],
            "same key back"
        );
        let wrong = SecretString::from("tiny lamp under the stair");
        assert!(
            matches!(slot.unlock(&wrong, &aad), Err(VaultError::BadSecret)),
            "wrong pass"
        );
        let flipped = binding(&vault, Profile::Real);
        assert!(
            matches!(slot.unlock(&pass, &flipped), Err(VaultError::BadSecret)),
            "profile"
        );
    }
}
