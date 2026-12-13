//! What a folder without `vault.json` still holds, told without any key.

use std::fs::File;
use std::io::{self, Read as _};
use std::path::Path;

use wa_domain::VaultId;

use crate::envelope::{Address, ObjectKind, is_unknown_format};
use crate::error::VaultError;
use crate::layout;

/// Enough bytes for the plain header of any envelope.
const PREFIX: u64 = 256;

/// Whether `dir` holds at least one object file, with or without `vault.json`.
///
/// # Errors
/// I/O errors.
pub fn has_objects(dir: &Path) -> Result<bool, VaultError> {
    layout::has_objects(dir)
}

/// Whether an object file in `dir` names another vault than `vault_id`, or has another format.
///
/// Reads plain envelope headers only: a consistency check, not proof. Files that are no
/// envelope name no vault.
///
/// # Errors
/// I/O errors.
pub fn has_foreign_objects(dir: &Path, vault_id: VaultId) -> Result<bool, VaultError> {
    for kind in ObjectKind::SYNCED {
        for id in layout::list(dir, kind)? {
            let path = layout::object_path(dir, kind, &id)?;
            let start = prefix(&path)?;
            let named = Address::peek(&start).map(|address| address.vault);
            let foreign = named.is_some_and(|vault| vault != *vault_id.as_bytes());
            if foreign || is_unknown_format(&start) {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// The vault that the envelope `sealed` names; `None` if it is no envelope.
pub fn named_vault(sealed: &[u8]) -> Option<VaultId> {
    Address::peek(sealed).map(|address| VaultId::from_bytes(address.vault))
}

fn prefix(path: &Path) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    File::open(path)?.take(PREFIX).read_to_end(&mut bytes)?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use secrecy::SecretString;
    use wa_domain::{Id, VaultId};

    use super::{has_foreign_objects, has_objects};
    use crate::fsx::write_atomic;
    use crate::{KdfParams, ObjectKind, Profile, Vault};

    #[test]
    fn objects_tell_their_vault_without_a_key() {
        let dir = tempfile::tempdir().unwrap();
        let passphrase = SecretString::from("a synthetic test passphrase");
        let kdf = KdfParams::fast_insecure();
        let (vault, _phrase) =
            Vault::create(dir.path(), &passphrase, Profile::Synthetic, kdf).unwrap();
        assert!(!has_objects(dir.path()).unwrap(), "a header is no object");
        let id = Id::<()>::from_bytes([1; 16]);
        vault.write(ObjectKind::Page, &id, b"x").unwrap();
        let junk = format!("pages/{}.wa", Id::<()>::from_bytes([2; 16]));
        write_atomic(&dir.path().join(junk), b"not an envelope").unwrap();
        assert!(has_objects(dir.path()).unwrap(), "objects");
        let own = has_foreign_objects(dir.path(), vault.vault_id()).unwrap();
        assert!(!own, "its own objects and junk are not foreign");
        let other = VaultId::from_bytes([9; 16]);
        assert!(has_foreign_objects(dir.path(), other).unwrap(), "foreign");
    }
}
