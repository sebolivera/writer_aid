//! Random identifiers shared by pages, vaults, devices and snapshots.

use core::cmp::Ordering;
use core::fmt;
use core::hash::{Hash, Hasher};
use core::marker::PhantomData;
use core::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

const ALPHABET: &[u8; 32] = b"0123456789abcdefghjkmnpqrstvwxyz";

/// Length of the text form of an [`Id`].
pub const ID_TEXT_LEN: usize = 26;

/// Tag for [`PageId`].
#[derive(Debug)]
pub struct PageTag;
/// Tag for [`VaultId`].
#[derive(Debug)]
pub struct VaultTag;
/// Tag for [`DeviceId`].
#[derive(Debug)]
pub struct DeviceTag;
/// Tag for [`SnapshotId`].
#[derive(Debug)]
pub struct SnapshotTag;
/// Tag for [`MarkId`].
#[derive(Debug)]
pub struct MarkTag;
/// Tag for [`RelationId`].
#[derive(Debug)]
pub struct RelationTag;

/// Identifies a page.
pub type PageId = Id<PageTag>;
/// Identifies a vault.
pub type VaultId = Id<VaultTag>;
/// Identifies one installation of the app (a device).
pub type DeviceId = Id<DeviceTag>;
/// Identifies a snapshot of a page.
pub type SnapshotId = Id<SnapshotTag>;
/// Identifies a reading mark on a page.
pub type MarkId = Id<MarkTag>;
/// Identifies a relationship between two pages.
pub type RelationId = Id<RelationTag>;

/// A random 128-bit identifier, written as 26 lowercase Crockford base32 characters.
///
/// The tag `K` only records what the id points at, so a [`PageId`] can never be
/// passed where a [`DeviceId`] is expected.
pub struct Id<K> {
    bytes: [u8; 16],
    tag: PhantomData<fn() -> K>,
}

/// Why a text could not be read as an [`Id`], or why one could not be created.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum IdError {
    /// The text is not exactly [`ID_TEXT_LEN`] characters long.
    #[error("an id must be {ID_TEXT_LEN} characters long")]
    Length,
    /// The text contains a character outside the base32 alphabet.
    #[error("an id may only contain the characters 0-9 and a-z except i, l, o, u")]
    Character,
    /// The first character is too large for a 128-bit value.
    #[error("an id is out of range")]
    Range,
    /// The operating system could not provide random bytes.
    #[error("no randomness available")]
    Random,
}

impl<K> Id<K> {
    /// Wraps raw bytes, for tests and decoding.
    pub const fn from_bytes(bytes: [u8; 16]) -> Self {
        Self {
            bytes,
            tag: PhantomData,
        }
    }

    /// Creates a fresh random id.
    ///
    /// # Errors
    /// Returns [`IdError::Random`] if the operating system has no randomness.
    pub fn random() -> Result<Self, IdError> {
        let mut bytes = [0_u8; 16];
        getrandom::fill(&mut bytes).map_err(|_err| IdError::Random)?;
        Ok(Self::from_bytes(bytes))
    }

    /// The raw 16 bytes.
    pub const fn as_bytes(&self) -> &[u8; 16] {
        &self.bytes
    }

    /// Parses the 26-character text form.
    ///
    /// # Errors
    /// Returns an [`IdError`] describing the first problem found.
    pub fn parse(text: &str) -> Result<Self, IdError> {
        if text.len() != ID_TEXT_LEN {
            return Err(IdError::Length);
        }
        let mut value: u128 = 0;
        for (position, byte) in text.bytes().enumerate() {
            let digit = ALPHABET
                .iter()
                .position(|candidate| *candidate == byte)
                .ok_or(IdError::Character)?;
            if position == 0 && digit > 7 {
                return Err(IdError::Range);
            }
            let digit = u128::try_from(digit).map_err(|_err| IdError::Range)?;
            value = (value << 5) | digit;
        }
        Ok(Self::from_bytes(value.to_be_bytes()))
    }
}

impl<K> fmt::Display for Id<K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let value = u128::from_be_bytes(self.bytes);
        for position in (0..ID_TEXT_LEN).rev() {
            let shift = u32::try_from(position * 5).map_err(|_err| fmt::Error)?;
            let digit = usize::try_from((value >> shift) & 0x1F).map_err(|_err| fmt::Error)?;
            let symbol = ALPHABET.get(digit).ok_or(fmt::Error)?;
            fmt::Write::write_char(f, char::from(*symbol))?;
        }
        Ok(())
    }
}

impl<K> fmt::Debug for Id<K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Id({self})")
    }
}

impl<K> FromStr for Id<K> {
    type Err = IdError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::parse(text)
    }
}

impl<K> Clone for Id<K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K> Copy for Id<K> {}

impl<K> PartialEq for Id<K> {
    fn eq(&self, other: &Self) -> bool {
        self.bytes == other.bytes
    }
}

impl<K> Eq for Id<K> {}

impl<K> PartialOrd for Id<K> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<K> Ord for Id<K> {
    fn cmp(&self, other: &Self) -> Ordering {
        self.bytes.cmp(&other.bytes)
    }
}

impl<K> Hash for Id<K> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.bytes.hash(state);
    }
}

impl<K> Serialize for Id<K> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de, K> Deserialize<'de> for Id<K> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::parse(&text).map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::{Id, IdError, PageId};

    #[test]
    fn text_form_round_trips() {
        let id = PageId::from_bytes([0xAB; 16]);
        let text = id.to_string();
        assert_eq!(text.len(), 26, "text form has a fixed length");
        assert_eq!(PageId::parse(&text), Ok(id), "parse inverts display");
    }

    #[test]
    fn extremes_round_trip() {
        for bytes in [[0_u8; 16], [0xFF; 16]] {
            let id = PageId::from_bytes(bytes);
            assert_eq!(
                PageId::parse(&id.to_string()),
                Ok(id),
                "edge value survives"
            );
        }
    }

    #[test]
    fn rejects_bad_text() {
        assert_eq!(
            PageId::parse("short"),
            Err(IdError::Length),
            "length is checked"
        );
        assert_eq!(
            PageId::parse("zzzzzzzzzzzzzzzzzzzzzzzzzz"),
            Err(IdError::Range),
            "overflowing first digit is rejected"
        );
        assert_eq!(
            PageId::parse("0000000000000000000000000u"),
            Err(IdError::Character),
            "letters outside the alphabet are rejected"
        );
    }

    #[test]
    fn random_ids_differ() {
        let first: Id<()> = Id::random().unwrap();
        let second: Id<()> = Id::random().unwrap();
        assert_ne!(first, second, "two random ids collide only by miracle");
    }
}
