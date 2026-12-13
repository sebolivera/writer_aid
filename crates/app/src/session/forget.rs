//! Forgetting the vault on this device: its local copy and local settings go, the sync
//! place stays untouched, and the next start finds no vault.

use std::io;
use std::path::{Path, PathBuf};

use wa_api::{FORGET_WORD, ForgetCheck, ForgetVault, RemoteKind, SessionStatus};
use wa_domain::DeviceId;
use wa_sync::{FORMAT_DIR, FORMAT3_DIR, SyncState};
use wa_vault::{Format, Vault};

use super::state::status_of;
use super::{Session, SessionManager, emit_session, lock_inner};
use crate::error::AppError;
use crate::export;
use crate::files::DeviceInfo;
use crate::sync::{RemoteConfig, SyncInfo};
use crate::typed_path::is_within;

/// What a forgotten `v2/` is renamed to, after the format folder's name, until deleted.
pub(crate) const ASIDE: &str = ".forgetting-";

/// `vault.forget_check`: where the vault syncs and what has not reached it yet.
pub(crate) fn check(manager: &SessionManager) -> Result<ForgetCheck, AppError> {
    let remote = manager.lock().remote.kind;
    Ok(ForgetCheck {
        remote,
        unsynced: unsynced(manager, remote)?,
    })
}

/// `vault.forget`: removes this device's vault folders (`v3/` of a followed re-key, then
/// `v2/`: the encrypted copies, the sync base, sealed sign-in, versions set aside,
/// settings, device identity) and starts over with no vault. Holds the create and round locks, so no round runs meanwhile.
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
    let root = manager.paths.of(Format::V2).format();
    if remote
        .folder
        .as_deref()
        .is_some_and(|place| overlaps(place, &root))
    {
        return Err(AppError::invalid(
            "the sync folder overlaps the app's data folder",
        ));
    }
    let aside = aside_name(manager.paths.root(), FORMAT_DIR)?;
    let followed = aside_name(manager.paths.root(), FORMAT3_DIR)?;
    lock_inner(&mut manager.lock());
    set_aside(&manager.paths.of(Format::V3).format(), &followed)?;
    set_aside(&root, &aside)?;
    sweep(manager.paths.root());
    reset(manager)?;
    log::info!("vault forgotten on this device");
    emit_session(manager);
    let mut inner = manager.lock();
    Ok(status_of(manager, &mut inner))
}

/// Whether the folder a remote syncs in `place` (its format folder) and `root` share files.
fn overlaps(place: &Path, root: &Path) -> bool {
    let synced = export::resolved(&place.join(FORMAT_DIR));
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

/// A fresh name beside the format folder `dir` in the data folder `root`, which must be
/// absolute.
fn aside_name(root: &Path, dir: &str) -> Result<PathBuf, AppError> {
    if root.as_os_str().is_empty() || !root.is_absolute() {
        return Err(AppError::invalid(
            "the app's data folder is not an absolute path",
        ));
    }
    let id = DeviceId::random().map_err(|_err| AppError::invalid("no randomness available"))?;
    Ok(root.join(format!("{dir}{ASIDE}{id}")))
}

/// Moves `v2/` out of the way in one step, so no start or round sees half of it. If the
/// rename fails nothing has changed.
fn set_aside(format: &Path, aside: &Path) -> Result<(), AppError> {
    match std::fs::rename(format, aside) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(err.into()),
    }
}

/// Deletes every `v2.forgetting-*` and `v3.forgetting-*` left in the data folder `root`;
/// symlinks are removed, never followed. Best effort: what stays is retried at the next start.
pub(crate) fn sweep(root: &Path) {
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    let prefixes = [FORMAT_DIR, FORMAT3_DIR].map(|dir| format!("{dir}{ASIDE}"));
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !prefixes.iter().any(|prefix| name.starts_with(prefix)) {
            continue;
        }
        let removed = match entry.file_type() {
            Ok(kind) if kind.is_dir() => std::fs::remove_dir_all(entry.path()),
            Ok(_link_or_file) => std::fs::remove_file(entry.path()),
            Err(err) => Err(err),
        };
        if removed.is_err() {
            log::warn!("a forgotten vault folder could not be deleted yet");
        }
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
    inner.shared = crate::shared::Shared::default();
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

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{ASIDE, aside_name};

    #[test]
    fn only_an_absolute_data_folder_is_set_aside() {
        for root in ["", "data", "./data"] {
            assert!(aside_name(Path::new(root), "v2").is_err(), "{root:?}");
        }
        let root = std::env::temp_dir();
        let aside = aside_name(&root, "v2").unwrap();
        assert_eq!(aside.parent(), Some(root.as_path()), "beside v2/");
        let name = aside.file_name().unwrap().to_string_lossy().into_owned();
        assert!(name.starts_with(&format!("v2{ASIDE}")), "{name}");
        assert_ne!(
            aside_name(&root, "v2").unwrap(),
            aside,
            "a fresh name each time"
        );
    }
}
