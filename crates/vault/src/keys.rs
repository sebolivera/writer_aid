//! The vault key and the subkeys derived from it with HKDF-SHA256.

use chacha20poly1305::XChaCha20Poly1305;
use chacha20poly1305::aead::KeyInit as _;
use hkdf::Hkdf;
use sha2::{Digest as _, Sha256};
use wa_domain::VaultId;
use zeroize::Zeroizing;

use crate::error::VaultError;
use crate::format::Format;
use crate::header::Profile;

/// Length of every symmetric key in this crate.
pub(crate) const KEY_LEN: usize = 32;

/// The random 256-bit vault key; wiped from RAM on drop, deliberately not `Debug`.
pub(crate) struct MasterKey(Zeroizing<[u8; KEY_LEN]>);

/// The subkey that encrypts every envelope of one vault, and the format they are in.
pub(crate) struct ObjectKey(Zeroizing<[u8; KEY_LEN]>, Format);

impl MasterKey {
    /// A fresh key from the operating system's randomness.
    pub(crate) fn random() -> Result<Self, VaultError> {
        let mut bytes = Zeroizing::new([0_u8; KEY_LEN]);
        getrandom::fill(bytes.as_mut_slice()).map_err(|_err| VaultError::Random)?;
        Ok(Self(bytes))
    }

    /// Wraps existing key bytes, such as those of a recovery phrase.
    pub(crate) fn from_bytes(bytes: &[u8; KEY_LEN]) -> Self {
        Self(Zeroizing::new(*bytes))
    }

    /// The raw key bytes.
    pub(crate) fn as_bytes(&self) -> &[u8; KEY_LEN] {
        &self.0
    }

    /// The envelope key of the vault `vault`. The profile is part of every subkey, so no
    /// key of a real vault ever opens a synthetic one, or the other way round.
    pub(crate) fn object_key(
        &self,
        vault: &VaultId,
        profile: Profile,
    ) -> Result<ObjectKey, VaultError> {
        self.object_key_in(Format::V2, vault, profile)
    }

    /// The envelope key of the vault `vault` of `format`.
    pub(crate) fn object_key_in(
        &self,
        format: Format,
        vault: &VaultId,
        profile: Profile,
    ) -> Result<ObjectKey, VaultError> {
        let key = self.subkey(vault, &format.label("objects"), profile)?;
        Ok(ObjectKey(key, format))
    }

    /// First 16 bytes of SHA-256 of the check subkey: tells a right key and
    /// profile from wrong ones.
    #[cfg(test)]
    pub(crate) fn key_check(
        &self,
        vault: &VaultId,
        profile: Profile,
    ) -> Result<[u8; 16], VaultError> {
        self.key_check_in(Format::V2, vault, profile)
    }

    /// The key check of the vault `vault` of `format`.
    pub(crate) fn key_check_in(
        &self,
        format: Format,
        vault: &VaultId,
        profile: Profile,
    ) -> Result<[u8; 16], VaultError> {
        let check = self.subkey(vault, &format.label("check"), profile)?;
        let digest: [u8; 32] = Sha256::digest(check.as_slice()).into();
        digest.first_chunk::<16>().copied().ok_or(VaultError::Kdf)
    }

    /// The key that wraps older vault keys in a format 3 header (`previous_keys`).
    pub(crate) fn previous_wrap_key(
        &self,
        vault: &VaultId,
        profile: Profile,
    ) -> Result<Zeroizing<[u8; KEY_LEN]>, VaultError> {
        self.subkey(vault, &Format::V3.label("previous-keys"), profile)
    }

    /// The tag that proves a holder of this key retired the keyslot `id` (a PRF, HKDF on
    /// the vault key, as every subkey).
    pub(crate) fn retire_tag(
        &self,
        vault: &VaultId,
        profile: Profile,
        id: &[u8; 16],
    ) -> Result<[u8; 16], VaultError> {
        let info = [Format::V3.label("retired").as_slice(), id.as_slice()].concat();
        let tag = self.subkey(vault, &info, profile)?;
        tag.first_chunk::<16>().copied().ok_or(VaultError::Kdf)
    }

    fn subkey(
        &self,
        vault: &VaultId,
        info: &[u8],
        profile: Profile,
    ) -> Result<Zeroizing<[u8; KEY_LEN]>, VaultError> {
        let mut okm = Zeroizing::new([0_u8; KEY_LEN]);
        Hkdf::<Sha256>::new(Some(vault.as_bytes()), self.0.as_slice())
            .expand_multi_info(&[info, &[profile.byte()]], okm.as_mut_slice())
            .map_err(|_err| VaultError::Kdf)?;
        Ok(okm)
    }
}

impl ObjectKey {
    /// The raw key bytes.
    pub(crate) fn as_bytes(&self) -> &[u8; KEY_LEN] {
        &self.0
    }

    /// The format of the envelopes it seals.
    pub(crate) const fn format(&self) -> Format {
        self.1
    }
}

/// The AEAD keyed with `key`.
pub(crate) fn cipher(key: &[u8; KEY_LEN]) -> XChaCha20Poly1305 {
    XChaCha20Poly1305::new(key.into())
}

/// `N` random bytes, for salts and nonces.
pub(crate) fn random_bytes<const N: usize>() -> Result<[u8; N], VaultError> {
    let mut bytes = [0_u8; N];
    getrandom::fill(&mut bytes).map_err(|_err| VaultError::Random)?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use wa_domain::VaultId;

    use super::{MasterKey, random_bytes};
    use crate::header::Profile::{Real, Synthetic};

    #[test]
    fn subkeys_depend_on_vault_and_purpose() {
        let master = MasterKey::from_bytes(&[7; 32]);
        let first = VaultId::from_bytes([1; 16]);
        let second = VaultId::from_bytes([2; 16]);
        let objects = master.object_key(&first, Real).unwrap();
        assert_ne!(
            objects.as_bytes(),
            master.as_bytes(),
            "subkey differs from master"
        );
        assert_ne!(
            objects.as_bytes(),
            master.object_key(&second, Real).unwrap().as_bytes(),
            "vault id salts the subkey"
        );
        assert_ne!(
            master.key_check(&first, Real).unwrap(),
            master.key_check(&second, Real).unwrap(),
            "key check is per vault"
        );
        assert_ne!(
            objects.as_bytes(),
            master.object_key(&first, Synthetic).unwrap().as_bytes(),
            "the profile is part of the objects key"
        );
        assert_ne!(
            master.key_check(&first, Real).unwrap(),
            master.key_check(&first, Synthetic).unwrap(),
            "and of the key check"
        );
    }

    #[test]
    fn random_keys_differ() {
        let first = MasterKey::random().unwrap();
        let second = MasterKey::random().unwrap();
        assert_ne!(first.as_bytes(), second.as_bytes(), "fresh keys are random");
        assert_ne!(random_bytes::<24>().unwrap(), [0; 24], "nonces are random");
    }
}
