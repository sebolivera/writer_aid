//! The stamp of a header: what binds device slots (fingerprint unlock) to it.

use sha2::{Digest as _, Sha256};

use super::Header;
use crate::error::VaultError;

/// SHA-256 of the vault id, profile, key check and every keyslot: it changes with any
/// new passphrase, recovery or vault key, and binds device slots to this header.
pub(crate) fn stamp(header: &Header) -> Result<[u8; 32], VaultError> {
    let slots = serde_json::to_vec(&header.keyslots).map_err(|_err| VaultError::BadHeader)?;
    let mut hash = Sha256::new();
    hash.update(header.format().label("header-stamp"));
    hash.update(header.vault_id.as_bytes());
    hash.update([header.profile.byte()]);
    hash.update(header.key_check.0);
    hash.update(&slots);
    Ok(hash.finalize().into())
}
