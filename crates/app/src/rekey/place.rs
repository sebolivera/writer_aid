//! A re-key in the sync place: every object sent to `v3/<new id>/`, the switch of
//! `v3/vault.json`, and the stub left in `v2/`.

use std::path::Path;

use wa_sync::{Expect, FORMAT_DIR, FORMAT3_DIR, Remote, SyncError};
use wa_vault::{Format, HEADER_FILE, Header, Moved, Vault, VaultError, moved_stub_of};

use super::journal::Journal;
use crate::error::AppError;
use crate::session::SessionManager;
use crate::sync::rekeyed::generation;

/// Why a re-key stops when another one switched first.
pub(super) const LOST: &str = "another device re-keyed this vault first. Nothing of yours \
     was lost: lock, then unlock with the passphrase set there";

/// Sends the stage, then switches; the files a crash already sent are kept.
///
/// # Errors
/// [`LOST`] when another re-key switched first, and the remote's errors, which a resume
/// takes up again.
pub(super) fn publish(
    manager: &SessionManager,
    remote: &mut dyn Remote,
    journal: &mut Journal,
    stage: &Path,
) -> Result<(), AppError> {
    let place = format!("{FORMAT3_DIR}/{}", generation(journal.vault_id));
    let files = files(stage)?;
    for (done, (path, bytes)) in files.iter().enumerate() {
        if path == HEADER_FILE {
            continue;
        }
        if !put_once(remote, &format!("{place}/{path}"), bytes)? {
            return Err(VaultError::Damaged.into());
        }
        manager.lock().rekey.done = u32::try_from(done + 1).unwrap_or(u32::MAX);
    }
    let header = std::fs::read(stage.join(HEADER_FILE))?;
    if !journal.switching {
        journal.switching = true;
        super::journal::save(&manager.paths, journal)?;
    }
    let path = format!("{FORMAT3_DIR}/{HEADER_FILE}");
    match remote.put(&path, &header, &Expect::Absent) {
        Ok(_rev) => Ok(()),
        Err(SyncError::Conflict(_)) if names_stage(&remote.get(&path)?.0, &header) => Ok(()),
        Err(SyncError::Conflict(_)) => Err(AppError::invalid(LOST)),
        Err(err) => Err(err.into()),
    }
}

/// Whether the header `there` names the staged vault (`staged`, its header bytes): same
/// vault id and key, whatever slots it holds since.
fn names_stage(there: &[u8], staged: &[u8]) -> bool {
    let parse = |bytes| Header::parse_in(bytes, Format::V3).ok();
    parse(there)
        .zip(parse(staged))
        .is_some_and(|(there, staged)| {
            there.vault_id() == staged.vault_id() && there.key_check() == staged.key_check()
        })
}

/// Whether the place names the staged vault, even with slots changed since: the switch
/// happened. Any other answer there (nothing, another re-key's header) means it did not.
///
/// # Errors
/// The remote's errors: then nobody can tell, and the re-key must not be cancelled.
pub(super) fn switched(remote: &mut dyn Remote, stage: &Path) -> Result<bool, AppError> {
    let header = std::fs::read(stage.join(HEADER_FILE))?;
    match remote.get(&format!("{FORMAT3_DIR}/{HEADER_FILE}")) {
        Ok((there, _rev)) => Ok(names_stage(&there, &header)),
        Err(SyncError::NotFound(_)) => Ok(false),
        Err(err) => Err(err.into()),
    }
}

/// Puts `bytes` at `path` unless a file is there; true if the file there is `bytes`.
fn put_once(remote: &mut dyn Remote, path: &str, bytes: &[u8]) -> Result<bool, AppError> {
    match remote.put(path, bytes, &Expect::Absent) {
        Ok(_rev) => Ok(true),
        Err(SyncError::Conflict(_)) => Ok(remote.get(path)?.0 == bytes),
        Err(err) => Err(err.into()),
    }
}

/// Makes `v2/vault.json` the stub of `old`, the format 2 header of this vault, so v0.4.1
/// stops before writing: written when missing, or over that header. True if it wrote.
///
/// # Errors
/// [`VaultError::BadHeader`] if `old` is not format 2; the remote's errors.
pub(crate) fn keep_stub(remote: &mut dyn Remote, old: &Header) -> Result<bool, AppError> {
    if old.format() != Format::V2 {
        return Err(VaultError::BadHeader.into());
    }
    let stub = moved_stub_of(old)?;
    let path = format!("{FORMAT_DIR}/{HEADER_FILE}");
    let expect = match remote.get(&path) {
        Err(SyncError::NotFound(_)) => Expect::Absent,
        Err(err) => return Err(err.into()),
        Ok((bytes, _rev)) if Moved::parse(&bytes).is_some() => return Ok(false),
        Ok((bytes, rev)) => match Header::parse_in(&bytes, Format::V2) {
            Ok(there) if there.vault_id() == old.vault_id() => Expect::Rev(rev),
            Ok(_) | Err(_) => return Ok(false),
        },
    };
    remote.put(&path, &stub, &expect)?;
    log::info!("the old folder of the sync place points to the re-keyed vault again");
    Ok(true)
}

/// The format 2 header of this device's old copy, if it is still here.
pub(crate) fn old_header(manager: &SessionManager) -> Option<Header> {
    Vault::read_header(&manager.paths.of(Format::V2).vault())
        .ok()
        .filter(|header| header.format() == Format::V2)
}

/// Files by `/`-separated path, with their bytes.
pub(super) type Files = Vec<(String, Vec<u8>)>;

/// Every file under `dir`, sorted.
pub(super) fn files(dir: &Path) -> Result<Files, AppError> {
    let mut found = Vec::new();
    let mut folders = vec![dir.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder)? {
            let path = entry?.path();
            if path.is_dir() {
                folders.push(path);
                continue;
            }
            let inside = path.strip_prefix(dir).map_err(|_err| AppError::Malformed)?;
            let names: Vec<_> = inside.iter().filter_map(|name| name.to_str()).collect();
            found.push((names.join("/"), std::fs::read(&path)?));
        }
    }
    found.sort();
    Ok(found)
}
