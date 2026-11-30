//! Encrypted on-disk vault for Writer Aid.
//!
//! A vault is a folder: a plain `vault.json` header with passphrase keyslots, and one
//! encrypted, padded envelope per object in `pages/`, `snapshots/` and `devices/`.
//! One random vault key encrypts everything; the passphrase (Argon2id) and the
//! 24-word [`RecoveryPhrase`] both lead back to it. Decrypted bytes exist only in RAM.
//! The byte format is specified in `docs/architecture/vault-format.md`.
//!
//! Read `AGENTS.md` next to this crate before changing anything.

mod envelope;
mod error;
pub mod fsx;
#[cfg(fuzzing)]
pub mod fuzzing;
mod header;
mod hex;
mod kdf;
mod keys;
mod keyslot;
mod layout;
mod padding;
mod recovery;
mod vault;
#[cfg(test)]
mod vectors;

pub use envelope::ObjectKind;
pub use error::VaultError;
pub use header::{Header, Profile};
pub use kdf::KdfParams;
pub use layout::HEADER_FILE;
pub use padding::MAX_PAYLOAD;
pub use recovery::RecoveryPhrase;
pub use secrecy::SecretString;
pub use vault::Vault;
pub use vault::peek::open_object;
pub use zeroize::Zeroizing;
