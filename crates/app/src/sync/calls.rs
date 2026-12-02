//! Calls that configure the remote: folder, disconnect, and what both share.
//!
//! The remote is only replaced under the round lock. Its sync base is dropped unless the
//! location is proven to be the same one: a base recorded elsewhere could make an older
//! version look newer. Nothing is saved before the remote passed its checks.

use std::sync::MutexGuard;

use wa_api::{ApiError, RemoteKind, SyncStatus};
use wa_sync::dropbox::RefreshToken;
use wa_sync::{FolderRemote, Remote, SyncError};
use wa_vault::fsx;

use super::join::{self, check_remote};
use super::round::round;
use super::{RemoteConfig, SyncInfo, attach_token, sync_reply, token};
use crate::error::AppError;
use crate::files;
use crate::session::{Session, SessionManager, outside_path};

/// `sync.connect_folder`: checks the folder, makes it the remote, syncs once.
pub(crate) fn connect_folder(manager: &SessionManager, path: &str) -> Result<SyncStatus, AppError> {
    let folder = outside_path(manager, path)?;
    if !folder.is_dir() {
        return Err(AppError::invalid(
            "that folder does not exist or its drive is not connected",
        ));
    }
    let remote = Box::new(FolderRemote::new(folder.clone()));
    let config = RemoteConfig {
        kind: RemoteKind::Folder,
        folder: Some(folder),
        ..RemoteConfig::default()
    };
    adopt_during(manager, &manager.rounds(), (config, None), remote)
}

/// [`adopt_during`] with its own round lock.
#[cfg(test)]
pub(crate) fn adopt(
    manager: &SessionManager,
    config: RemoteConfig,
    token: Option<RefreshToken>,
    remote: Box<dyn Remote + Send>,
) -> Result<SyncStatus, AppError> {
    adopt_during(manager, &manager.rounds(), (config, token), remote)
}

/// Checks an authenticated `remote`, makes it this device's remote and syncs once. The
/// caller already holds the round lock `rounds`.
///
/// An empty remote is taken for a first upload, but not where this device already synced:
/// there its vault went missing, and only disconnecting first makes it a fresh start.
pub(super) fn adopt_during(
    manager: &SessionManager,
    rounds: &MutexGuard<'_, ()>,
    (mut config, token): (RemoteConfig, Option<RefreshToken>),
    mut remote: Box<dyn Remote + Send>,
) -> Result<SyncStatus, AppError> {
    let held = check_remote(&mut *remote, &manager.paths.vault(), manager.fence)?;
    let old = manager.lock().remote.clone();
    let same_place =
        old.kind == config.kind && old.folder == config.folder && old.app_key == config.app_key;
    config.fresh = !held;
    if same_place && !held && !old.fresh {
        return Err(SyncError::Vanished.into());
    }
    join::mark(&manager.paths)?;
    let proven = same_place && config.location.is_some() && old.location == config.location;
    switch(manager, (config, proven), token, remote)?;
    log::info!("sync connected");
    Ok(round(manager, rounds))
}

/// `sync.unreadable_versions`: how many vault files and versions set aside could not be read.
pub(crate) fn unreadable_versions(manager: &SessionManager) -> Result<u32, AppError> {
    match &manager.lock().session {
        Session::Unlocked(open) => Ok(open.unreadable_files()),
        Session::Locked => Err(ApiError::Locked.into()),
        Session::NoVault => Err(ApiError::NoVault.into()),
    }
}

/// `sync.disconnect`: stops syncing and forgets the remote and its credentials. Vault files
/// stay, even those of an unfinished join.
pub(crate) fn disconnect(manager: &SessionManager) -> Result<SyncStatus, AppError> {
    let _rounds = manager.rounds();
    forget_remote(manager, RemoteConfig::default(), false)?;
    log::info!("sync disconnected");
    Ok(sync_reply(manager))
}

/// Makes `config` the remote, with its token and an already opened `remote`. The sync base
/// is kept only if the location is `proven` to be the one it was recorded against.
fn switch(
    manager: &SessionManager,
    (config, proven): (RemoteConfig, bool),
    token: Option<RefreshToken>,
    remote: Box<dyn Remote + Send>,
) -> Result<(), AppError> {
    forget_remote(manager, config, proven)?;
    let mut guard = manager.lock();
    let inner = &mut *guard;
    inner.token = token;
    inner.live = Some(remote);
    attach_token(manager, inner);
    Ok(())
}

/// Saves `config` and drops everything that belonged to the previous remote, a sign-in
/// under way included. The base goes first, so it never outlives its config.
fn forget_remote(
    manager: &SessionManager,
    config: RemoteConfig,
    keep_base: bool,
) -> Result<(), AppError> {
    let mut guard = manager.lock();
    let inner = &mut *guard;
    if !keep_base {
        fsx::remove_optional(&manager.paths.sync_state())?;
    }
    token::forget(&manager.paths)?;
    files::write_json(&manager.paths.remote(), &config)?;
    inner.remote = config;
    inner.sync = SyncInfo {
        pending_locked: inner.sync.pending_locked,
        ..SyncInfo::default()
    };
    inner.login = None;
    inner.token = None;
    inner.token_sealed = false;
    inner.live = None;
    Ok(())
}
