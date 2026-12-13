//! Re-key: a new vault key and id, every object copied under it into a format 3 folder,
//! whose `vault.json` is written last
//! ([ADR 0020](../../../../docs/adr/0020-passphrase-change-and-rekey.md)).
//!
//! The old vault is never changed. Objects are copied payload for payload, so records of
//! newer versions pass through unread; one that cannot be read stops the re-key.

use std::path::Path;

use secrecy::SecretString;
use wa_domain::{Id, VaultId};

use super::{Vault, recover};
use crate::envelope::ObjectKind;
use crate::error::VaultError;
use crate::format::Format;
use crate::header::Header;
use crate::header::v3::{self, Moved, PreviousKey};
use crate::kdf::KdfParams;
use crate::keys::MasterKey;
use crate::recovery::RecoveryPhrase;

/// Re-keys `old` into the empty folder `root` under `passphrase`: the new format 3 vault.
///
/// Answers it with its new recovery phrase. `vault.json` is written last, so a folder
/// without it holds an unfinished re-key, never a vault.
///
/// # Errors
/// [`VaultError::Retired`] for an older generation, [`VaultError::RekeyPlace`] for `old`'s
/// own folder, [`VaultError::AlreadyExists`] if `root` holds a vault or objects,
/// [`VaultError::Damaged`] for an object that cannot be read or did not copy exactly;
/// [`VaultError::KdfSettings`] as for [`Vault::create`]; I/O errors.
pub fn rekey(
    old: &Vault,
    root: &Path,
    passphrase: &SecretString,
    kdf: KdfParams,
) -> Result<(Vault, RecoveryPhrase), VaultError> {
    if old.retired {
        return Err(VaultError::Retired);
    }
    if root == old.dir {
        return Err(VaultError::RekeyPlace);
    }
    if Vault::exists(root) || crate::layout::has_objects(root)? {
        return Err(VaultError::AlreadyExists);
    }
    let master = MasterKey::random()?;
    let vault_id = VaultId::random().map_err(|_err| VaultError::Random)?;
    let header = Header::fresh_in(Format::V3, vault_id, old.profile(), &master)?
        .with_passphrase(&master, passphrase, kdf)?;
    let previous = previous_keys(old, &master, &header)?;
    let new = Vault::assemble(root, v3::succeeding(header, &old.header, previous), master)?;
    copy_all(old, &new)?;
    recover::save_new(&new.dir, &new.header)?;
    let phrase = RecoveryPhrase::from_key(&new.master);
    Ok((new, phrase))
}

/// The vault key of `vault`, for the header bindings it checks.
pub(crate) const fn master_of(vault: &Vault) -> &MasterKey {
    &vault.master
}

/// The 24 words of `vault`'s key: after a re-key, the new ones to show.
pub fn recovery_phrase(vault: &Vault) -> RecoveryPhrase {
    RecoveryPhrase::from_key(&vault.master)
}

/// Opens, read-only, the older generation `vault_id` of `current` in `dir`, with the key
/// `current` keeps for it: to read what a stale device wrote there.
///
/// # Errors
/// [`VaultError::BadSecret`] if `current` keeps no key for it, [`VaultError::BadHeader`]
/// if that key does not match.
pub fn open_previous(current: &Vault, dir: &Path, vault_id: VaultId) -> Result<Vault, VaultError> {
    let key = v3::previous_keys(&current.header)
        .iter()
        .find(|key| key.vault_id() == vault_id)
        .ok_or(VaultError::BadSecret)?;
    let (master, header) = key.unwrap(&current.master, &current.header)?;
    let mut vault = Vault::assemble(dir, header, master)?;
    vault.retired = true;
    Ok(vault)
}

/// The `vault.json` stub that replaces `old`'s header once it moved.
///
/// # Errors
/// [`VaultError::BadHeader`] if it cannot be serialized.
pub fn moved_stub(old: &Vault) -> Result<Vec<u8>, VaultError> {
    moved_stub_of(&old.header)
}

/// [`moved_stub`] of the vault `header` describes, without its key.
///
/// # Errors
/// [`VaultError::BadHeader`] if it cannot be serialized.
pub fn moved_stub_of(header: &Header) -> Result<Vec<u8>, VaultError> {
    Moved::of(header).to_json()
}

fn previous_keys(
    old: &Vault,
    master: &MasterKey,
    header: &Header,
) -> Result<Vec<PreviousKey>, VaultError> {
    let mut keys = vec![PreviousKey::wrap(master, header, &old.header, &old.master)?];
    for older in v3::previous_keys(&old.header) {
        let (key, before) = older.unwrap(&old.master, &old.header)?;
        keys.push(PreviousKey::wrap(master, header, &before, &key)?);
    }
    Ok(keys)
}

fn copy_all(old: &Vault, new: &Vault) -> Result<(), VaultError> {
    for kind in ObjectKind::SYNCED {
        for raw in old.list(kind)? {
            let id = Id::<()>::from_bytes(raw);
            let data = old.read(kind, &id)?.ok_or(VaultError::Damaged)?;
            new.write(kind, &id, &data)?;
            if new.read(kind, &id)?.as_deref() != Some(&*data) {
                return Err(VaultError::Damaged);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
