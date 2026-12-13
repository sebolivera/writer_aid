//! The old key's folder after a re-key: its stub kept in the sync place, the late writes
//! counted, and its removal once every device followed.

use wa_api::{ApiError, RekeyStatus, RemoteKind};
use wa_sync::{FORMAT_DIR, Remote, Scope, SyncState, Versioned};
use wa_vault::{Format, HEADER_FILE, Moved, fsx};

use super::{journal, place, status};
use crate::error::AppError;
use crate::session::SessionManager;
use crate::session::follow::STALE;

/// After a format 3 round, while the old copy is here: writes the stub again if the place
/// lost it, and answers how many files changed in the place's old folder since this device
/// last synced it. Problems are logged: the round itself went well.
pub(crate) fn after_round(manager: &SessionManager, remote: &mut dyn Remote) -> Option<u32> {
    if manager.paths.active() != Format::V3 {
        return None;
    }
    let old = place::old_header(manager)?;
    if let Err(err) = place::keep_stub(remote, &old) {
        log::warn!("the stub of the old folder could not be checked: {err}");
    }
    let state = SyncState::load(manager.paths.of(Format::V2).sync_state()).ok()?;
    match Versioned::scoped(remote, Scope::V2).list() {
        Ok(listed) => Some(u32::try_from(state.changed_there(&listed)).unwrap_or(u32::MAX)),
        Err(err) => {
            log::warn!("the old folder could not be listed: {err}");
            None
        },
    }
}

/// `rekey.remove_old`: removes the old key's files from the sync place (its stub stays,
/// so older versions still stop) and this device's old copy.
///
/// # Errors
/// Refused before the re-key is complete here, while what this device wrote under the old
/// key waits to be brought over, or while a device in the list has not followed.
pub(crate) fn remove_old(manager: &SessionManager) -> Result<RekeyStatus, AppError> {
    let paths = &manager.paths;
    let rounds = manager.rounds();
    let old = paths.of(Format::V2);
    if paths.active() != Format::V3 || journal::load(paths).is_some() {
        return Err(AppError::invalid("finish the re-key first"));
    }
    if paths.local().join(STALE).is_file() {
        return Err(AppError::invalid(
            "what this device wrote under the old key is not brought over yet: sync first",
        ));
    }
    refuse_behind(manager)?;
    let remote_set = manager.lock().remote.kind != RemoteKind::None;
    if remote_set {
        let status = crate::sync::round(manager, &rounds);
        if status.phase != wa_api::SyncPhase::Idle {
            return Err(AppError::invalid("sync must work to remove the old folder"));
        }
        let mut remote = manager
            .lock()
            .live
            .take()
            .ok_or_else(|| AppError::invalid("sync must work to remove the old folder"))?;
        let removed = stub_kept(manager, &mut *remote).and_then(|()| remove_there(&mut *remote));
        manager.lock().live = Some(remote);
        removed?;
    }
    for gone in [old.vault(), old.kept()] {
        match std::fs::remove_dir_all(&gone) {
            Err(err) if err.kind() != std::io::ErrorKind::NotFound => return Err(err.into()),
            _done => {},
        }
    }
    for file in [old.sync_state(), old.dropbox_secret(), old.biometric()] {
        fsx::remove_optional(&file)?;
    }
    log::info!("the old key's folder was removed");
    Ok(status(manager))
}

/// Refuses while a device in the list has not followed the re-key.
fn refuse_behind(manager: &SessionManager) -> Result<(), AppError> {
    let mut inner = manager.lock();
    let open = inner.session.unlocked_mut().ok_or(ApiError::Locked)?;
    let list = open.workspace.devices().list();
    if let Some(behind) = list.devices.iter().find(|row| row.followed != Some(true)) {
        return Err(AppError::invalid(&format!(
            "{} has not unlocked with the new passphrase yet: its late writes could still be \
             in the old folder",
            behind.name
        )));
    }
    Ok(())
}

/// Writes the stub of the old folder if it is missing, then checks it is there: older
/// versions must still stop once the files under the old key are gone.
fn stub_kept(manager: &SessionManager, remote: &mut dyn Remote) -> Result<(), AppError> {
    if let Some(old) = place::old_header(manager) {
        place::keep_stub(remote, &old)?;
    }
    let path = format!("{FORMAT_DIR}/{HEADER_FILE}");
    let (there, _rev) = remote.get(&path)?;
    if Moved::parse(&there).is_none() {
        return Err(AppError::invalid(
            "the old folder of the sync place does not say the vault moved: nothing was removed",
        ));
    }
    Ok(())
}

/// Deletes every file of the place's old folder but its stub.
fn remove_there(remote: &mut dyn Remote) -> Result<(), AppError> {
    let mut old = Versioned::scoped(remote, Scope::V2);
    for entry in old.list()? {
        if entry.path != HEADER_FILE && !entry.unreadable {
            old.delete(&entry.path, &entry.rev)?;
        }
    }
    Ok(())
}
