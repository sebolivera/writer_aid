//! Sync: the remote configuration, its status, and rounds mirroring the vault folder.

mod calls;
mod guard;
mod outcome;
mod peek;
mod round;
mod sink;
mod token;

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use wa_api::{GetPage, PageView, RemoteKind, Request, SyncPhase, SyncStatus};
use wa_domain::Timestamp;
use wa_sync::dropbox::{DropboxRemote, RefreshToken};
use wa_sync::{FolderRemote, Remote, SyncError, UreqHttp};
use wa_vault::{HEADER_FILE, Header, Vault, VaultError};

pub(crate) use self::calls::{connect_folder, disconnect, dropbox_begin, dropbox_finish};
pub(crate) use self::round::{sync_now, tick_sync};
use crate::error::{AppError, sync_reason};
use crate::fence::Fence;
use crate::session::{Event, Inner, Session, SessionManager, Unlocked, is_open_conflict};

/// The remote this device syncs with, saved in `local/remote.json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct RemoteConfig {
    /// Which kind of remote.
    pub(crate) kind: RemoteKind,
    /// The folder, for [`RemoteKind::Folder`].
    #[serde(default)]
    pub(crate) folder: Option<PathBuf>,
    /// The writer's Dropbox app key, for [`RemoteKind::Dropbox`].
    #[serde(default)]
    pub(crate) app_key: Option<String>,
}

impl Default for RemoteConfig {
    fn default() -> Self {
        Self {
            kind: RemoteKind::None,
            folder: None,
            app_key: None,
        }
    }
}

/// Sync bookkeeping, in memory only.
#[derive(Debug)]
pub(crate) struct SyncInfo {
    /// What sync is doing.
    pub(crate) phase: SyncPhase,
    /// When the last round succeeded.
    pub(crate) last_success: Option<Timestamp>,
    /// When the last round started.
    pub(crate) last_round: Option<Timestamp>,
    /// When the workspace last wrote a file.
    pub(crate) last_write: Option<Timestamp>,
    /// Unsynced writes while no store counts them (locked).
    pub(crate) pending_locked: u32,
}

impl Default for SyncInfo {
    fn default() -> Self {
        Self {
            phase: SyncPhase::Idle,
            last_success: None,
            last_round: None,
            last_write: None,
            pending_locked: 0,
        }
    }
}

/// The sync status, or `None` without a remote.
pub(crate) fn sync_status_of(manager: &SessionManager, inner: &mut Inner) -> Option<SyncStatus> {
    if inner.remote.kind == RemoteKind::None {
        return None;
    }
    let now = manager.clock.now();
    let (pending, conflicts) = match &mut inner.session {
        Session::Unlocked(unlocked) => (
            unlocked.workspace.store().pending(),
            open_conflicts(unlocked, now),
        ),
        Session::Locked | Session::NoVault => (inner.sync.pending_locked, 0),
    };
    Some(SyncStatus {
        remote: inner.remote.kind,
        phase: inner.sync.phase.clone(),
        pending,
        conflicts,
        last_success: inner.sync.last_success,
    })
}

/// The status sync calls answer; remote `none` when nothing is configured.
pub(crate) fn sync_reply(manager: &SessionManager) -> SyncStatus {
    let mut inner = manager.lock();
    sync_status_of(manager, &mut inner).unwrap_or(SyncStatus {
        remote: RemoteKind::None,
        phase: SyncPhase::Idle,
        pending: 0,
        conflicts: 0,
        last_success: None,
    })
}

/// Tells the UI the sync status.
pub(crate) fn emit_sync(manager: &SessionManager) {
    let status = sync_reply(manager);
    manager.emit(Event::Sync(status));
}

/// While unlocked with Dropbox: seals a freshly linked token, or opens the sealed one.
pub(crate) fn attach_token(manager: &SessionManager, inner: &mut Inner) {
    if inner.remote.kind != RemoteKind::Dropbox {
        return;
    }
    let Some(unlocked) = inner.session.unlocked_mut() else {
        return;
    };
    let vault = unlocked.vault();
    if let Some(token) = &inner.token {
        if !inner.token_sealed {
            match token::seal(vault, &manager.paths, token) {
                Ok(()) => inner.token_sealed = true,
                Err(err) => log::warn!("the Dropbox token could not be sealed: {err}"),
            }
        }
        return;
    }
    match token::open(vault, &manager.paths) {
        Ok(found) => {
            inner.token_sealed = found.is_some();
            inner.token = found;
        },
        Err(err) => log::warn!("the sealed Dropbox token could not be opened: {err}"),
    }
}

/// Opens the remote `config` describes.
pub(crate) fn open_remote(
    config: &RemoteConfig,
    token: Option<&RefreshToken>,
) -> Result<Box<dyn Remote + Send>, AppError> {
    match config.kind {
        RemoteKind::None => Err(AppError::invalid("no remote is configured")),
        RemoteKind::Folder => {
            let folder = config
                .folder
                .clone()
                .ok_or_else(|| AppError::invalid("the sync folder is not set"))?;
            Ok(Box::new(FolderRemote::new(folder)))
        },
        RemoteKind::Dropbox => {
            let (Some(app_key), Some(token)) = (&config.app_key, token) else {
                return Err(AppError::invalid("Dropbox needs to be connected again"));
            };
            let remote = DropboxRemote::new(UreqHttp::new(), app_key, token::copy(token));
            Ok(Box::new(remote))
        },
    }
}

/// Refuses a remote holding another vault, or a vault this build must not touch.
pub(crate) fn check_remote(
    remote: &mut dyn Remote,
    vault_dir: &Path,
    fence: Fence,
) -> Result<(), AppError> {
    let bytes = match remote.get(HEADER_FILE) {
        Ok((bytes, _rev)) => bytes,
        Err(SyncError::NotFound(_)) => return Ok(()),
        Err(err) => return Err(err.into()),
    };
    let theirs = Header::parse(&bytes)?;
    fence.check(theirs.profile())?;
    match Vault::read_header(vault_dir) {
        Ok(ours) if ours.vault_id() != theirs.vault_id() => {
            Err(AppError::invalid("that remote holds another vault"))
        },
        Ok(_) | Err(VaultError::NotFound) => Ok(()),
        Err(err) => Err(err.into()),
    }
}

/// The phase a failed round leaves behind.
pub(crate) fn failed_phase(err: &AppError) -> SyncPhase {
    match err {
        AppError::Sync(SyncError::Offline(_)) => SyncPhase::Offline,
        AppError::Sync(sync) => SyncPhase::Error(sync_reason(sync).to_owned()),
        AppError::Api(api) => SyncPhase::Error(api.to_string()),
        AppError::Vault(_) | AppError::Io(_) | AppError::Malformed => {
            SyncPhase::Error(err.to_string())
        },
    }
}

/// Counts the open conflict copies, forgetting those trashed, purged or untagged.
fn open_conflicts(unlocked: &mut Unlocked, now: Timestamp) -> u32 {
    let ids: Vec<_> = unlocked.conflicts.iter().copied().collect();
    for id in ids {
        let open = Request::new(&GetPage { id })
            .and_then(|request| unlocked.workspace.handle(&request, now))
            .ok()
            .and_then(|reply| serde_json::from_value::<PageView>(reply).ok())
            .is_some_and(|view| is_open_conflict(&view.page));
        if !open {
            unlocked.conflicts.remove(&id);
        }
    }
    u32::try_from(unlocked.conflicts.len()).unwrap_or(u32::MAX)
}
