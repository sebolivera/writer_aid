//! The one error type of this crate.

use std::io;

/// Everything that can go wrong in the vault.
///
/// Messages never contain passphrases, recovery words, keys or writing.
#[derive(Debug, thiserror::Error)]
pub enum VaultError {
    /// Reading or writing a vault file failed.
    #[error("vault file access failed: {0}")]
    Io(#[from] io::Error),
    /// The passphrase or recovery phrase does not unlock this vault.
    #[error("wrong passphrase or recovery phrase")]
    BadSecret,
    /// The folder holds no vault.
    #[error("no vault found in this folder")]
    NotFound,
    /// The folder already holds a vault.
    #[error("a vault already exists in this folder")]
    AlreadyExists,
    /// `vault.json` is malformed or inconsistent.
    #[error("the vault header is malformed")]
    BadHeader,
    /// `vault.json` has an older format that this version never opens or changes.
    #[error(
        "this vault was made by an old test version of the app. It was not opened or changed. \
         Move its folder away to start a new vault, and sync to a new, empty place"
    )]
    OldFormat,
    /// `vault.json` has a format from a later version of the app.
    #[error("this vault needs a newer version of the app. It was not opened or changed")]
    NewerFormat,
    /// `vault.json` is the stub of a vault that was re-keyed into `v3/` (ADR 0020).
    #[error("this vault was re-keyed and moved to a new folder: unlock it with the new passphrase")]
    Moved,
    /// A write to an older key generation, opened only to read a stale device's files.
    #[error("this is an older key generation of the vault: it is only read, never written")]
    Retired,
    /// A re-key was asked to write into a format 2 folder.
    #[error("a re-key needs a format 3 folder of its own")]
    RekeyPlace,
    /// An encrypted object was altered, truncated, or belongs to another object or vault.
    #[error("an encrypted object is damaged or misplaced")]
    Damaged,
    /// Key derivation costs are out of range, or below the floor for a real vault.
    #[error("key derivation settings are out of range or too weak for a real vault")]
    KdfSettings,
    /// Key derivation failed, usually for lack of memory.
    #[error("key derivation failed")]
    Kdf,
    /// A recovery phrase must have exactly 24 words.
    #[error("a recovery phrase has exactly 24 words")]
    PhraseLength,
    /// The word at this 1-based position is not in the BIP39 English list.
    #[error("word {0} of the recovery phrase is not in the word list")]
    UnknownWord(usize),
    /// The recovery phrase checksum does not match: most likely a typo.
    #[error("the recovery phrase contains a typo")]
    PhraseChecksum,
    /// The payload is larger than [`MAX_PAYLOAD`](crate::MAX_PAYLOAD).
    #[error("the object is too large to store")]
    TooLarge,
    /// Objects of this kind are never stored in the vault folder.
    #[error("this kind of object is not stored in the vault folder")]
    NotStored,
    /// The operating system could not provide random bytes.
    #[error("no randomness available")]
    Random,
}
