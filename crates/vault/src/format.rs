//! The vault formats this build reads: 2, and 3 for a re-keyed vault
//! ([ADR 0020](../../../docs/adr/0020-passphrase-change-and-rekey.md)).
//!
//! Format 3 is format 2's cryptography with `v3` labels and magic `WAV3`; its objects live
//! in a folder named after the vault id, next to the `vault.json` that names it.

use std::path::{Path, PathBuf};

use wa_domain::{Id, VaultId};

/// A vault format.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Format {
    /// One vault key for the vault's whole life, objects next to `vault.json`.
    V2,
    /// One key generation per vault id, objects in `<vault id>/`.
    V3,
}

impl Format {
    /// The `format` number in `vault.json`.
    pub const fn number(self) -> u32 {
        match self {
            Self::V2 => 2,
            Self::V3 => 3,
        }
    }

    /// The format numbered `number`, if this build reads it.
    pub const fn from_number(number: u32) -> Option<Self> {
        match number {
            2 => Some(Self::V2),
            3 => Some(Self::V3),
            _ => None,
        }
    }

    /// The first four bytes of each of its envelopes.
    pub(crate) const fn magic(self) -> [u8; 4] {
        match self {
            Self::V2 => *b"WAV2",
            Self::V3 => *b"WAV3",
        }
    }

    /// The format whose envelopes start with `magic`.
    pub(crate) fn from_magic(magic: [u8; 4]) -> Option<Self> {
        [Self::V2, Self::V3]
            .into_iter()
            .find(|format| format.magic() == magic)
    }

    /// The domain-separation label of `purpose`: `writer-aid/v<n>/<purpose>`.
    pub(crate) fn label(self, purpose: &str) -> Vec<u8> {
        format!("writer-aid/v{}/{purpose}", self.number()).into_bytes()
    }

    /// Where the objects of `vault` live, `dir` holding its `vault.json`.
    pub(crate) fn objects_dir(self, dir: &Path, vault: VaultId) -> PathBuf {
        match self {
            Self::V2 => dir.to_path_buf(),
            Self::V3 => dir.join(Id::<()>::from_bytes(*vault.as_bytes()).to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Format;

    #[test]
    fn format_2_labels_stay_byte_for_byte() {
        assert_eq!(Format::V2.label("objects"), b"writer-aid/v2/objects");
        assert_eq!(Format::V3.label("check"), b"writer-aid/v3/check");
        assert_eq!(Format::from_magic(*b"WAV3"), Some(Format::V3));
        assert_eq!(Format::from_number(4), None, "newer");
    }
}
