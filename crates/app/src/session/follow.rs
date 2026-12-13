//! Following a re-key (ADR 0020): the unlock that moves this device into `v3/`, and the
//! import of what it wrote under the old key and never sent.
//!
//! The format 2 folder is never changed or removed: it stays the only copy of that work
//! until the copies are in the new vault. `v3/local/active` is written last, so a crash
//! before it leaves the device on format 2, ready to follow again.

use std::path::Path;

use secrecy::SecretString;
use wa_domain::{Id, VaultId};
use wa_vault::{Format, ObjectKind, Vault, fsx, open_object, open_previous};

use super::Inner;
use crate::error::AppError;
use crate::fence::Fence;
use crate::load::Object;
use crate::paths::Paths;
use crate::sync::rekeyed;

/// In `v3/local/`: the old vault whose unsent writes still have to be carried over.
pub(crate) const STALE: &str = "stale.json";

/// Unlocks the re-keyed vault this device staged, and moves the device into it. `None`
/// unless `passphrase` opens the staged header and it proves to follow the vault here
/// (it holds this vault's key): then the usual unlock goes on, so the old passphrase
/// always opens the copy here.
///
/// # Errors
/// Any error reading the vaults or writing `v3/local/`, which leaves format 2 in use.
pub(crate) fn unlock(
    paths: &Paths,
    fence: Fence,
    passphrase: &SecretString,
) -> Result<Option<Vault>, AppError> {
    if rekeyed::staged(paths).is_none() {
        return Ok(None);
    }
    let (old_paths, new_paths) = (paths.of(Format::V2), paths.of(Format::V3));
    let Ok(new) = Vault::unlock(&new_paths.vault(), passphrase) else {
        return Ok(None);
    };
    fence.check(new.profile())?;
    let before = Vault::read_header(&old_paths.vault())?;
    let Ok(old) = open_previous(&new, &old_paths.vault(), before.vault_id()) else {
        log::warn!("the staged re-key does not hold this vault's key: not followed");
        return Ok(None);
    };
    carry_secret(&old, &new, &old_paths, &new_paths)?;
    let stale = serde_json::to_vec(&before.vault_id()).map_err(|_err| AppError::Malformed)?;
    fsx::write_atomic(&new_paths.local().join(STALE), &stale)?;
    fsx::write_atomic(&paths.active_marker(), b"")?;
    log::info!("followed a re-key: this device now uses format 3");
    Ok(Some(new))
}

/// The sealed Dropbox sign-in, sealed again under the new key.
pub(crate) fn carry_secret(
    old: &Vault,
    new: &Vault,
    from: &Paths,
    to: &Paths,
) -> Result<(), AppError> {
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

/// After a round that brought everything: sets aside, to import, every version the old
/// copy here holds, its own conflicts too. Import keeps only what the new vault lacks: what
/// this device never sent, and what reached `v2/` after the re-key copied it (catch-up).
/// Done once; on any error all of it is retried.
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
    let mut count = 0_usize;
    for folder in ObjectKind::SYNCED
        .into_iter()
        .filter_map(ObjectKind::folder)
    {
        for entry in listed(&old_paths.vault().join(folder))? {
            let name = entry
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or_default();
            let object = Object::parse(&format!("{folder}/{name}"));
            count += usize::from(carry(&old, vault, object, (&entry, "stale"), paths)?);
        }
    }
    for (n, kept) in listed(&old_paths.kept())?.iter().enumerate() {
        let tag = format!("stale-kept{n}");
        count += usize::from(carry(&old, vault, kept_object(kept), (kept, &tag), paths)?);
    }
    Ok(count)
}

/// Seals one old version again under the new key, into `local/conflicts/` as
/// `<folder>-<id>-<tag>.wa`. Carrying it again writes the same file, and importing a
/// version already held adds nothing, so a crash before `stale.json` is removed is safe.
fn carry(
    old: &Vault,
    new: &Vault,
    object: Option<Object>,
    (source, tag): (&Path, &str),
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
    let target = paths.kept().join(format!("{folder}-{id}-{tag}.wa"));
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
