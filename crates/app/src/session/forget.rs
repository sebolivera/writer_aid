//! Forgetting the vault on this device: its local copy and local settings go, the sync
//! place stays untouched, and the next start finds no vault.

use std::io;
use std::path::Path;

use wa_api::{FORGET_WORD, ForgetCheck, ForgetVault, RemoteKind, SessionStatus};
use wa_sync::SyncState;
use wa_vault::Vault;

use super::state::status_of;
use super::{Session, SessionManager, emit_session, lock_inner};
use crate::error::AppError;
use crate::export;
use crate::files::DeviceInfo;
use crate::sync::{RemoteConfig, SyncInfo};
use crate::typed_path::is_within;

/// `vault.forget_check`: where the vault syncs and what has not reached it yet.
pub(crate) fn check(manager: &SessionManager) -> Result<ForgetCheck, AppError> {
    let remote = manager.lock().remote.kind;
    Ok(ForgetCheck {
        remote,
        unsynced: unsynced(manager, remote)?,
    })
}

/// `vault.forget`: removes this device's vault folder (`v2/`: the encrypted copy, the
/// sync base, sealed sign-in, versions set aside, settings, device identity) and starts
/// over with no vault. Holds the create and round locks, so no round runs meanwhile.
pub(crate) fn forget(
    manager: &SessionManager,
    call: &ForgetVault,
) -> Result<SessionStatus, AppError> {
    if !call.confirm.trim().eq_ignore_ascii_case(FORGET_WORD) {
        return Err(AppError::invalid("type the word forget to confirm"));
    }
    let _creating = manager.creating();
    let _rounds = manager.rounds();
    let remote = manager.lock().remote.clone();
    if unsynced(manager, remote.kind)? > 0 && !call.lose_unsynced {
        return Err(AppError::invalid("some changes have not synced yet"));
    }
    let root = manager.paths.format();
    if remote
        .folder
        .as_deref()
        .is_some_and(|place| overlaps(place, &root))
    {
        return Err(AppError::invalid(
            "the sync folder overlaps the app's data folder",
        ));
    }
    lock_inner(&mut manager.lock());
    remove_all(&root)?;
    reset(manager)?;
    log::info!("vault forgotten on this device");
    emit_session(manager);
    let mut inner = manager.lock();
    Ok(status_of(manager, &mut inner))
}

/// Whether the folder a remote syncs in `place` (its format folder) and `root` share files.
fn overlaps(place: &Path, root: &Path) -> bool {
    let synced = export::resolved(&place.join(wa_sync::FORMAT_DIR));
    let root = export::resolved(root);
    is_within(&synced, &root) || is_within(&root, &synced)
}

/// Vault files the sync place does not hold yet, plus versions set aside here. Without a
/// remote every file counts: this device holds the only copy.
fn unsynced(manager: &SessionManager, remote: RemoteKind) -> Result<u32, AppError> {
    let paths = &manager.paths;
    if !Vault::exists(&paths.vault()) {
        return Ok(0);
    }
    let files = if remote == RemoteKind::None {
        SyncState::load(paths.local().join("never-synced.json"))?
    } else {
        SyncState::load(paths.sync_state())?
    }
    .unsent(&paths.vault())?;
    let kept = count_files(&paths.kept())?;
    Ok(u32::try_from(files.saturating_add(kept)).unwrap_or(u32::MAX))
}

fn count_files(dir: &Path) -> Result<usize, AppError> {
    match std::fs::read_dir(dir) {
        Ok(entries) => Ok(entries.count()),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(0),
        Err(err) => Err(err.into()),
    }
}

fn remove_all(dir: &Path) -> Result<(), AppError> {
    match std::fs::remove_dir_all(dir) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(err.into()),
    }
}

/// Puts the session back as on a first start: no vault, no remote, default settings and a
/// new device identity.
fn reset(manager: &SessionManager) -> Result<(), AppError> {
    let device = DeviceInfo::load_or_create(&manager.paths.device())?;
    let settings = crate::settings::load(&manager.paths.settings());
    let mut guard = manager.lock();
    let inner = &mut *guard;
    inner.session = Session::NoVault;
    inner.device = device;
    inner.settings = settings;
    inner.remote = RemoteConfig::default();
    inner.sync = SyncInfo::default();
    inner.login = None;
    inner.token = None;
    inner.token_sealed = false;
    inner.live = None;
    inner.background = None;
    Ok(())
}
