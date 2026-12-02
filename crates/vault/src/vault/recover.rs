//! Headers: the one to keep or rebuild for the recovery phrase, a re-read one, a new one.

use std::path::Path;

use wa_domain::VaultId;

use crate::envelope::{self, Address, MAX_ENVELOPE, ObjectKind};
use crate::error::VaultError;
use crate::header::{Header, Profile};
use crate::keys::MasterKey;
use crate::layout;

/// The existing header if `master` matches it, or a new one rebuilt from the objects.
pub(super) fn header_for(dir: &Path, master: &MasterKey) -> Result<Header, VaultError> {
    match super::Vault::read_header(dir) {
        Ok(header) if header.accepts(master)? => Ok(header),
        Ok(_) => Err(VaultError::BadSecret),
        Err(VaultError::NotFound | VaultError::BadHeader) => {
            let (vault_id, profile) = told_by_objects(dir, master)?;
            Header::fresh(vault_id, profile, master)
        },
        Err(other) => Err(other),
    }
}

/// `header` if it belongs to `vault` and its key, else [`VaultError::BadSecret`].
pub(super) fn same_vault(header: Header, vault: &super::Vault) -> Result<Header, VaultError> {
    if header.vault_id() == vault.vault_id() && header.accepts(&vault.master)? {
        Ok(header)
    } else {
        Err(VaultError::BadSecret)
    }
}

/// Writes `header` as `vault.json`, replacing the old one atomically.
pub(super) fn save(dir: &Path, header: &Header) -> Result<(), VaultError> {
    crate::fsx::write_atomic(&layout::header_path(dir), &header.to_json()?)?;
    Ok(())
}

/// Writes the header of a new vault; [`VaultError::AlreadyExists`] if one is there.
pub(super) fn save_new(dir: &Path, header: &Header) -> Result<(), VaultError> {
    crate::fsx::write_new(&layout::header_path(dir), &header.to_json()?).map_err(|err| {
        if err.kind() == std::io::ErrorKind::AlreadyExists {
            VaultError::AlreadyExists
        } else {
            VaultError::Io(err)
        }
    })
}

/// The vault id and profile of the first object that `master` decrypts.
fn told_by_objects(dir: &Path, master: &MasterKey) -> Result<(VaultId, Profile), VaultError> {
    let mut seen_any = false;
    for kind in ObjectKind::SYNCED {
        for id in layout::list(dir, kind)? {
            let path = layout::object_path(dir, kind, &id)?;
            let Some(bytes) = layout::read_limited(&path, MAX_ENVELOPE)? else {
                continue;
            };
            let Some(address) = Address::peek(&bytes) else {
                continue;
            };
            seen_any = true;
            let vault_id = VaultId::from_bytes(address.vault);
            for profile in [Profile::Real, Profile::Synthetic] {
                let key = master.object_key(&vault_id, profile)?;
                if envelope::open(&key, &address, &bytes).is_ok() {
                    return Ok((vault_id, profile));
                }
            }
        }
    }
    Err(if seen_any {
        VaultError::BadSecret
    } else {
        VaultError::NotFound
    })
}
