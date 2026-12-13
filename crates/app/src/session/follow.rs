//! Following a re-key (ADR 0020): the unlock that moves this device into `v3/`, and the
//! import of what it wrote under the old key and never sent.
//!
//! The format 2 folder is never changed or removed: it stays the only copy of that work
//! until the copies are in the new vault. `v3/local/active` is written last, so a crash
//! before it leaves the device on format 2, ready to follow again.

use std::path::Path;

use secrecy::SecretString;
use wa_domain::{Id, VaultId};
use wa_sync::SyncState;
use wa_vault::{Format, ObjectKind, Vault, VaultError, fsx, open_object, open_previous};

use super::Inner;
use crate::error::AppError;
use crate::fence::Fence;
use crate::load::Object;
use crate::paths::Paths;
use crate::sync::rekeyed;

/// In `v3/local/`: the old vault whose unsent writes still have to be carried over.
const STALE: &str = "stale.json";

/// Unlocks the re-keyed vault this device staged, and moves the device into it. `None`
/// if nothing is staged: the usual unlock goes on.
///
/// # Errors
/// [`VaultError::Moved`] for the old passphrase, [`VaultError::BadSecret`] for a wrong one,
/// and any error reading the vaults or writing `v3/local/`, which leaves format 2 in use.
pub(crate) fn unlock(
    paths: &Paths,
    fence: Fence,
    passphrase: &SecretString,
) -> Result<Option<Vault>, AppError> {
    if rekeyed::staged(paths).is_none() {
        return Ok(None);
    }
    let (old_paths, new_paths) = (paths.of(Format::V2), paths.of(Format::V3));
    let new = match Vault::unlock(&new_paths.vault(), passphrase) {
        Ok(vault) => vault,
        Err(VaultError::BadSecret) => {
            let old = Vault::unlock(&old_paths.vault(), passphrase);
            return Err(if old.is_ok() {
                VaultError::Moved
            } else {
                VaultError::BadSecret
            }
            .into());
        },
        Err(err) => return Err(err.into()),
    };
    fence.check(new.profile())?;
    let before = Vault::read_header(&old_paths.vault())?;
    let old = open_previous(&new, &old_paths.vault(), before.vault_id())?;
    carry_secret(&old, &new, &old_paths, &new_paths)?;
    let stale = serde_json::to_vec(&before.vault_id()).map_err(|_err| AppError::Malformed)?;
    fsx::write_atomic(&new_paths.local().join(STALE), &stale)?;
    fsx::write_atomic(&paths.active_marker(), b"")?;
    log::info!("followed a re-key: this device now uses format 3");
    Ok(Some(new))
}

/// The sealed Dropbox sign-in, sealed again under the new key.
fn carry_secret(old: &Vault, new: &Vault, from: &Paths, to: &Paths) -> Result<(), AppError> {
    let Some(sealed) = fsx::read_optional(&from.dropbox_secret())? else {
        return Ok(());
    };
    let Ok(plain) = old.open(&sealed) else {
        log::warn!("the sealed Dropbox sign-in could not be carried over");
        return Ok(());
    };
    fsx::write_atomic(&to.dropbox_secret(), &new.seal(&plain)?)?;
    Ok(())
}

/// After a round that brought everything: sets aside, as copies to import, what this
/// device wrote under the old key and never sent. Done once; what fails is retried.
pub(crate) fn import_stale(inner: &mut Inner, paths: &Paths) {
    let file = paths.local().join(STALE);
    if paths.active() != Format::V3 || !file.is_file() {
        return;
    }
    let Some(open) = inner.session.unlocked_mut() else {
        return;
    };
    match carry_stale(open.vault(), paths, &file) {
        Ok(count) => {
            if let Err(err) = fsx::remove_optional(&file) {
                log::warn!("the stale import is done but its note stays: {err}");
            }
            log::info!("{count} versions written under the old key are set aside to import");
        },
        Err(err) => log::warn!("versions written under the old key wait: {err}"),
    }
}

fn carry_stale(vault: &Vault, paths: &Paths, file: &Path) -> Result<usize, AppError> {
    let bytes = fsx::read_optional(file)?.unwrap_or_default();
    let id: VaultId = serde_json::from_slice(&bytes).map_err(|_err| AppError::Malformed)?;
    let old_paths = paths.of(Format::V2);
    let old = open_previous(vault, &old_paths.vault(), id)?;
    let state = SyncState::load(old_paths.sync_state())?;
    let mut count = 0_usize;
    for path in state.unsent_paths(&old_paths.vault())? {
        let source = old_paths.vault().join(&path);
        count += usize::from(carry(&old, vault, Object::parse(&path), &source, paths)?);
    }
    for kept in listed(&old_paths.kept())? {
        let object = kept_object(&kept);
        count += usize::from(carry(&old, vault, object, &kept, paths)?);
    }
    Ok(count)
}

/// Seals one old version again under the new key, into `local/conflicts/`.
fn carry(
    old: &Vault,
    new: &Vault,
    object: Option<Object>,
    source: &Path,
    paths: &Paths,
) -> Result<bool, AppError> {
    let Some(object) = object.filter(|object| object.kind != ObjectKind::Device) else {
        return Ok(false);
    };
    let Some(sealed) = fsx::read_optional(source)? else {
        return Ok(false);
    };
    let id = Id::<()>::from_bytes(object.id);
    let Ok(plain) = open_object(old, object.kind, &id, &sealed) else {
        log::warn!("an old version could not be read and stays in the format 2 folder");
        return Ok(false);
    };
    let resealed = wa_vault::seal_object(new, object.kind, &id, &plain)?;
    let (folder, _name) = object.parts();
    let target = paths.kept().join(format!("{folder}-{id}-stale.wa"));
    fsx::write_atomic(&target, &resealed)?;
    Ok(true)
}

/// The files of `folder`, none without it.
fn listed(folder: &Path) -> Result<Vec<std::path::PathBuf>, AppError> {
    match std::fs::read_dir(folder) {
        Ok(entries) => Ok(entries
            .filter_map(|entry| Some(entry.ok()?.path()))
            .collect()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(err) => Err(err.into()),
    }
}

/// The object a version set aside is of: `<folder>-<id>-<anything>.wa`.
fn kept_object(file: &Path) -> Option<Object> {
    let mut parts = file.file_stem()?.to_str()?.splitn(3, '-');
    let (folder, id) = (parts.next()?, parts.next()?);
    Object::parse(&format!("{folder}/{id}.wa"))
}
