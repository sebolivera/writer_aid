//! Re-key: a new vault key and id, every object copied under it into a format 3 folder,
//! then one write of `vault.json` switches to it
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
use crate::header::v3::{Moved, PreviousKey};
use crate::kdf::KdfParams;
use crate::keys::MasterKey;
use crate::recovery::RecoveryPhrase;

/// Re-keys `old` into the format 3 folder `root` under `passphrase`: answers the new vault
/// and its new recovery phrase. `root` is `old`'s own folder if `old` is format 3.
///
/// # Errors
/// [`VaultError::Retired`] for an older generation, [`VaultError::RekeyPlace`] for a
/// format 2 folder, [`VaultError::AlreadyExists`] if another re-key switched `root` first,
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
    if old.format() == Format::V2 && root == old.dir {
        return Err(VaultError::RekeyPlace);
    }
    let master = MasterKey::random()?;
    let vault_id = VaultId::random().map_err(|_err| VaultError::Random)?;
    let header = Header::fresh_in(Format::V3, vault_id, old.profile(), &master)?
        .with_passphrase(&master, passphrase, kdf)?;
    let previous = previous_keys(old, &master, &header)?;
    let new = Vault::assemble(root, header.succeeding(&old.header, previous), master)?;
    if new.objects_dir.exists() {
        return Err(VaultError::AlreadyExists);
    }
    copy_all(old, &new)?;
    switch(old, &new)?;
    let phrase = RecoveryPhrase::from_key(&new.master);
    Ok((new, phrase))
}

/// Reads the header of the format 3 vault in `root` (a `v3/` folder).
///
/// # Errors
/// As [`Vault::read_header`].
pub fn read_rekeyed_header(root: &Path) -> Result<Header, VaultError> {
    header_in(root, Format::V3)
}

/// Unlocks the format 3 vault in `root` with its passphrase.
///
/// # Errors
/// As [`Vault::unlock`].
pub fn unlock_rekeyed(root: &Path, passphrase: &SecretString) -> Result<Vault, VaultError> {
    let header = header_in(root, Format::V3)?;
    let master = header.unlock(passphrase)?;
    Vault::assemble(root, header, master)
}

/// The header of `format` in `dir`.
pub(crate) fn header_in(dir: &Path, format: Format) -> Result<Header, VaultError> {
    let path = crate::layout::header_path(dir);
    let bytes = crate::layout::read_limited(&path, crate::header::MAX_HEADER_LEN)?;
    Header::parse_in(&bytes.ok_or(VaultError::NotFound)?, format)
}

/// Opens, read-only, the older generation `vault_id` of `current` in `dir`, with the key
/// `current` keeps for it: to read what a stale device wrote there.
///
/// # Errors
/// [`VaultError::BadSecret`] if `current` keeps no key for it, [`VaultError::BadHeader`]
/// if that key does not match.
pub fn open_previous(current: &Vault, dir: &Path, vault_id: VaultId) -> Result<Vault, VaultError> {
    let key = current
        .header
        .previous_keys()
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
    Moved::of(&old.header).to_json()
}

fn previous_keys(
    old: &Vault,
    master: &MasterKey,
    header: &Header,
) -> Result<Vec<PreviousKey>, VaultError> {
    let mut keys = vec![PreviousKey::wrap(master, header, &old.header, &old.master)?];
    for older in old.header.previous_keys() {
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

/// One write of `vault.json`: a new one, or replacing `old`'s in its own format 3 folder.
fn switch(old: &Vault, new: &Vault) -> Result<(), VaultError> {
    let replaces = old.format() == Format::V3 && old.dir == new.dir;
    if !replaces {
        return recover::save_new(&new.dir, &new.header);
    }
    let current = header_in(&new.dir, Format::V3)?;
    if current.vault_id() != old.vault_id() {
        return Err(VaultError::AlreadyExists);
    }
    recover::save(&new.dir, &new.header)
}

#[cfg(test)]
mod tests;
