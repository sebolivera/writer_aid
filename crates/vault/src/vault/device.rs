//! Device slots: the vault key sealed under a random secret that this device's hardware
//! keeps (on Android, a Keystore key behind the fingerprint). See ADR 0023.
//!
//! The sealed key is bound to the header's stamp (vault id, profile, key check, keyslots),
//! so a new passphrase, a recovery or a new vault key leaves every device slot useless.

use core::fmt;
use std::path::Path;

use chacha20poly1305::Tag;
use chacha20poly1305::aead::AeadInOut as _;
use zeroize::Zeroizing;

use super::Vault;
use crate::error::VaultError;
use crate::header::Header;
use crate::keys::{self, KEY_LEN, MasterKey};

const NONCE_LEN: usize = 24;
const TAG_LEN: usize = 16;
/// Length of [`DeviceSlot::sealed`]: nonce, sealed key, tag.
pub const SEALED_LEN: usize = NONCE_LEN + KEY_LEN + TAG_LEN;

/// The random secret that opens a device slot; wiped on drop, never `Debug`-printed.
pub struct DeviceSecret(Zeroizing<[u8; KEY_LEN]>);

impl DeviceSecret {
    /// The secret from its 32 bytes.
    ///
    /// # Errors
    /// [`VaultError::BadSecret`] for any other length.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, VaultError> {
        let array: [u8; KEY_LEN] = bytes.try_into().map_err(|_err| VaultError::BadSecret)?;
        Ok(Self(Zeroizing::new(array)))
    }

    /// The raw bytes, to hand to the hardware key store.
    pub fn as_bytes(&self) -> &[u8; KEY_LEN] {
        &self.0
    }
}

impl fmt::Debug for DeviceSecret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("DeviceSecret(..)")
    }
}

/// A new device slot: the secret for the key store, and the sealed key for a local file.
#[derive(Debug)]
pub struct DeviceSlot {
    /// Goes to the hardware key store, never to disk as is.
    pub secret: DeviceSecret,
    /// The vault key sealed under `secret`; useless without it. Kept in a local file.
    pub sealed: Vec<u8>,
    /// The header stamp the slot is bound to; tells a stale slot without the secret.
    pub stamp: [u8; 32],
}

/// Seals the key of `vault` under a fresh secret, bound to its current header.
///
/// # Errors
/// [`VaultError::Random`] without randomness; [`VaultError::BadHeader`] if the header
/// cannot be serialized.
pub fn device_slot(vault: &Vault) -> Result<DeviceSlot, VaultError> {
    let secret = DeviceSecret(Zeroizing::new(keys::random_bytes::<KEY_LEN>()?));
    let stamp = crate::header::stamp::stamp(&vault.header)?;
    let nonce = keys::random_bytes::<NONCE_LEN>()?;
    let mut key = Zeroizing::new(*vault.master.as_bytes());
    let tag = keys::cipher(secret.as_bytes())
        .encrypt_inout_detached(
            (&nonce).into(),
            &aad(vault.header.format(), &stamp),
            key.as_mut_slice().into(),
        )
        .map_err(|_err| VaultError::Kdf)?;
    let mut sealed = Vec::with_capacity(SEALED_LEN);
    sealed.extend_from_slice(&nonce);
    sealed.extend_from_slice(key.as_slice());
    sealed.extend_from_slice(&tag);
    Ok(DeviceSlot {
        secret,
        sealed,
        stamp,
    })
}

/// The stamp of the header in `dir`, to compare with [`DeviceSlot::stamp`] before asking
/// for the fingerprint.
///
/// # Errors
/// The errors of [`Vault::read_header`].
pub fn header_stamp(dir: &Path) -> Result<[u8; 32], VaultError> {
    crate::header::stamp::stamp(&Vault::read_header(dir)?)
}

/// Unlocks the vault in `dir` with a device slot.
///
/// # Errors
/// [`VaultError::BadSecret`] if the secret is wrong, the sealed bytes were altered, or the
/// header changed since the slot was made (new passphrase, recovery, new vault key); plus
/// the errors of [`Vault::read_header`].
pub fn unlock_with_device(
    dir: &Path,
    secret: &DeviceSecret,
    sealed: &[u8],
) -> Result<Vault, VaultError> {
    let header = Vault::read_header(dir)?;
    let master = open(&header, secret, sealed)?;
    Vault::assemble(dir, header, master)
}

fn open(header: &Header, secret: &DeviceSecret, sealed: &[u8]) -> Result<MasterKey, VaultError> {
    let (nonce, rest) = sealed
        .split_first_chunk::<NONCE_LEN>()
        .ok_or(VaultError::BadSecret)?;
    let (body, tag) = rest
        .split_first_chunk::<KEY_LEN>()
        .ok_or(VaultError::BadSecret)?;
    let tag = <&Tag>::try_from(tag).map_err(|_err| VaultError::BadSecret)?;
    let mut key = Zeroizing::new(*body);
    keys::cipher(secret.as_bytes())
        .decrypt_inout_detached(
            nonce.into(),
            &aad(header.format(), &crate::header::stamp::stamp(header)?),
            key.as_mut_slice().into(),
            tag,
        )
        .map_err(|_err| VaultError::BadSecret)?;
    let master = MasterKey::from_bytes(&key);
    if header.accepts(&master)? {
        Ok(master)
    } else {
        Err(VaultError::BadSecret)
    }
}

fn aad(format: crate::format::Format, stamp: &[u8; 32]) -> Vec<u8> {
    let mut aad = format.label("device-slot");
    aad.reserve(stamp.len());
    aad.extend_from_slice(stamp);
    aad
}

#[cfg(test)]
mod tests;
