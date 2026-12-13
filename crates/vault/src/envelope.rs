//! Envelope v2: the encrypted, padded container that holds every object.
//!
//! `"WAV2" | kind | vault id | object id | nonce | ciphertext ‖ tag`; the 61 header
//! bytes are the AAD. See `docs/architecture/vault-format.md`.

#[cfg(test)]
mod tests;

use chacha20poly1305::Tag;
use chacha20poly1305::aead::AeadInOut as _;
use zeroize::Zeroizing;

use crate::error::VaultError;
use crate::format::Format;
use crate::keys::{self, ObjectKey};
use crate::padding::{self, LENGTH_PREFIX, MAX_PAYLOAD, MIN_PADDED};

/// What the magic of every format starts with.
const FAMILY: &[u8] = b"WAV";
const NONCE_LEN: usize = 24;
const TAG_LEN: usize = 16;

/// Bytes before the ciphertext, all authenticated as AAD.
pub(crate) const HEADER_LEN: usize = 61;

/// Upper bound on the size of any envelope (Padmé adds less than 1/8).
pub(crate) const MAX_ENVELOPE: usize = HEADER_LEN + MAX_PAYLOAD + MAX_PAYLOAD / 8 + TAG_LEN;

/// What an encrypted object holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ObjectKind {
    /// A page of the binder or wiki, in `pages/`.
    Page,
    /// A frozen copy of a page, in `snapshots/`.
    Snapshot,
    /// State owned by one device, in `devices/`.
    Device,
    /// A device-local secret from [`Vault::seal`](crate::Vault::seal), kept outside the folder.
    Secret,
    /// A relationship between two pages, in `relations/` (ADR 0018).
    Relation,
    /// A reading mark on a page, in `marks/` (ADR 0019).
    Mark,
}

impl ObjectKind {
    /// The kinds stored in, and synced with, the vault folder.
    pub const SYNCED: [Self; 5] = [
        Self::Page,
        Self::Snapshot,
        Self::Device,
        Self::Relation,
        Self::Mark,
    ];

    /// The folder holding this kind, or `None` for [`ObjectKind::Secret`].
    pub const fn folder(self) -> Option<&'static str> {
        match self {
            Self::Page => Some("pages"),
            Self::Snapshot => Some("snapshots"),
            Self::Device => Some("devices"),
            Self::Relation => Some("relations"),
            Self::Mark => Some("marks"),
            Self::Secret => None,
        }
    }

    const fn byte(self) -> u8 {
        match self {
            Self::Page => 1,
            Self::Snapshot => 2,
            Self::Device => 3,
            Self::Secret => 4,
            Self::Relation => 5,
            Self::Mark => 6,
        }
    }

    const fn from_byte(byte: u8) -> Option<Self> {
        match byte {
            1 => Some(Self::Page),
            2 => Some(Self::Snapshot),
            3 => Some(Self::Device),
            4 => Some(Self::Secret),
            5 => Some(Self::Relation),
            6 => Some(Self::Mark),
            _ => None,
        }
    }
}

/// Where an envelope belongs: checked on open and authenticated as AAD.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Address {
    pub(crate) kind: ObjectKind,
    pub(crate) vault: [u8; 16],
    pub(crate) object: [u8; 16],
}

impl Address {
    /// The address of `object` of `kind` in the vault `vault`.
    pub(crate) const fn of(kind: ObjectKind, vault: wa_domain::VaultId, object: &[u8; 16]) -> Self {
        Self {
            kind,
            vault: *vault.as_bytes(),
            object: *object,
        }
    }

    /// Reads the address of an envelope of format 2 or 3 without decrypting it.
    pub(crate) fn peek(envelope: &[u8]) -> Option<Self> {
        let (header, _) = envelope.split_first_chunk::<HEADER_LEN>()?;
        parse_header(header).map(|(address, _, _)| address)
    }
}

/// Whether `bytes` are an envelope of a format other than `format`, the one of its folder.
pub fn is_other_format(bytes: &[u8], format: Format) -> bool {
    bytes.starts_with(FAMILY) && !bytes.starts_with(&format.magic())
}

/// Whether `bytes` are an envelope of a format this build does not read at all.
pub(crate) fn is_unknown_format(bytes: &[u8]) -> bool {
    let magic = bytes.first_chunk::<4>().copied();
    bytes.starts_with(FAMILY) && magic.and_then(Format::from_magic).is_none()
}

fn parse_header(header: &[u8; HEADER_LEN]) -> Option<(Address, Format, [u8; NONCE_LEN])> {
    let (magic, rest) = header.split_first_chunk::<4>()?;
    let (kind, rest) = rest.split_first()?;
    let (vault, rest) = rest.split_first_chunk::<16>()?;
    let (object, nonce) = rest.split_first_chunk::<16>()?;
    let format = Format::from_magic(*magic)?;
    let address = Address {
        kind: ObjectKind::from_byte(*kind)?,
        vault: *vault,
        object: *object,
    };
    Some((address, format, nonce.try_into().ok()?))
}

/// Encrypts `payload` for `address` under a fresh random nonce.
pub(crate) fn seal(
    key: &ObjectKey,
    address: &Address,
    payload: &[u8],
) -> Result<Vec<u8>, VaultError> {
    seal_with_nonce(key, address, &keys::random_bytes::<NONCE_LEN>()?, payload)
}

/// [`seal`] with a chosen nonce, for test vectors.
pub(crate) fn seal_with_nonce(
    key: &ObjectKey,
    address: &Address,
    nonce: &[u8; NONCE_LEN],
    payload: &[u8],
) -> Result<Vec<u8>, VaultError> {
    let padded = padding::padded_len(payload.len()).ok_or(VaultError::TooLarge)?;
    let length = u32::try_from(payload.len()).map_err(|_err| VaultError::TooLarge)?;
    let mut out = Vec::with_capacity(HEADER_LEN + padded + TAG_LEN);
    out.extend_from_slice(&key.format().magic());
    out.push(address.kind.byte());
    out.extend_from_slice(&address.vault);
    out.extend_from_slice(&address.object);
    out.extend_from_slice(nonce);
    out.extend_from_slice(&length.to_le_bytes());
    out.extend_from_slice(payload);
    out.resize(HEADER_LEN + padded, 0);
    let (header, body) = out
        .split_at_mut_checked(HEADER_LEN)
        .ok_or(VaultError::TooLarge)?;
    let tag = keys::cipher(key.as_bytes())
        .encrypt_inout_detached(nonce.into(), header, body.into())
        .map_err(|_err| VaultError::TooLarge)?;
    out.extend_from_slice(&tag);
    Ok(out)
}

/// Decrypts an envelope that must belong to `expected`; any mismatch is [`VaultError::Damaged`].
pub(crate) fn open(
    key: &ObjectKey,
    expected: &Address,
    envelope: &[u8],
) -> Result<Zeroizing<Vec<u8>>, VaultError> {
    let (header, rest) = envelope
        .split_first_chunk::<HEADER_LEN>()
        .ok_or(VaultError::Damaged)?;
    let (address, format, nonce) = parse_header(header).ok_or(VaultError::Damaged)?;
    let body_len = rest.len().checked_sub(TAG_LEN).ok_or(VaultError::Damaged)?;
    if address != *expected || format != key.format() || body_len < MIN_PADDED {
        return Err(VaultError::Damaged);
    }
    let (body, tag) = rest.split_at_checked(body_len).ok_or(VaultError::Damaged)?;
    let tag = <&Tag>::try_from(tag).map_err(|_err| VaultError::Damaged)?;
    let mut plain = Zeroizing::new(body.to_vec());
    keys::cipher(key.as_bytes())
        .decrypt_inout_detached((&nonce).into(), header, plain.as_mut_slice().into(), tag)
        .map_err(|_err| VaultError::Damaged)?;
    unpad(&plain)
}

fn unpad(plain: &[u8]) -> Result<Zeroizing<Vec<u8>>, VaultError> {
    let (length, rest) = plain
        .split_first_chunk::<LENGTH_PREFIX>()
        .ok_or(VaultError::Damaged)?;
    let length =
        usize::try_from(u32::from_le_bytes(*length)).map_err(|_err| VaultError::Damaged)?;
    if padding::padded_len(length) != Some(plain.len()) {
        return Err(VaultError::Damaged);
    }
    let (payload, fill) = rest.split_at_checked(length).ok_or(VaultError::Damaged)?;
    if fill.iter().any(|byte| *byte != 0) {
        return Err(VaultError::Damaged);
    }
    Ok(Zeroizing::new(payload.to_vec()))
}
