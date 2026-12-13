//! Sync: the remote configuration, its status, and rounds mirroring the vault folder.

mod calls;
mod dropbox;
mod guard;
mod import;
mod join;
mod keep;
mod keep_mark;
mod outcome;
mod peek;
pub(crate) mod rekeyed;
mod round;
mod sink;
mod token;

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use wa_api::{GetPage, PageView, RemoteKind, Request, SyncPhase, SyncProblem, SyncStatus};
use wa_domain::Timestamp;
use wa_sync::dropbox::{DropboxRemote, RefreshToken};
use wa_sync::{FolderRemote, Http, Remote, UreqHttp};

#[cfg(test)]
pub(crate) use self::calls::adopt;
pub(crate) use self::calls::{connect_folder, disconnect, unreadable_versions};
#[cfg(test)]
pub(crate) use self::dropbox::finish_with;
pub(crate) use self::dropbox::{dropbox_begin, dropbox_finish, dropbox_pending, expire_login};
pub(crate) use self::outcome::{failed_phase, problem_of};
pub(crate) use self::round::{round, sync_now, tick_sync};
pub(crate) use self::{import::import_kept, join::forget_join, join::refuse_create};
use crate::error::AppError;
use crate::session::{Event, Inner, Session, SessionManager, Unlocked, is_open_conflict};

/// Why a Dropbox remote without a token cannot sync.
const RECONNECT: &str = "Dropbox needs to be connected again";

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
    /// A fingerprint proving which location this is, if the remote has a stable identity:
    /// the Dropbox app key and account. The sync base always belongs to it.
    #[serde(default)]
    pub(crate) location: Option<String>,
    /// Connected empty on purpose, and no round has succeeded since: only then may a round
    /// upload to a remote without `vault.json`.
    #[serde(default)]
    pub(crate) fresh: bool,
}

impl Default for RemoteConfig {
    fn default() -> Self {
        Self {
            kind: RemoteKind::None,
            folder: None,
            app_key: None,
            location: None,
            fresh: false,
        }
    }
}

/// Sync bookkeeping, in memory only.
#[derive(Debug)]
pub(crate) struct SyncInfo {
    /// What sync is doing.
    pub(crate) phase: SyncPhase,
    /// What a failed phase is about, if the UI explains it itself.
    pub(crate) problem: Option<SyncProblem>,
    /// When the last round succeeded.
    pub(crate) last_success: Option<Timestamp>,
    /// When the last round started.
    pub(crate) last_round: Option<Timestamp>,
    /// When the workspace last wrote a file.
    pub(crate) last_write: Option<Timestamp>,
    /// Unsynced writes while no store counts them (locked).
    pub(crate) pending_locked: u32,
    /// The last round saw a vault of another format in the place.
    pub(crate) other_versions: bool,
    /// Vault paths the last finished round could not read or write.
    pub(crate) failed_files: Vec<String>,
}

impl Default for SyncInfo {
    fn default() -> Self {
        Self {
            phase: SyncPhase::Idle,
            problem: None,
            last_success: None,
            last_round: None,
            last_write: None,
            pending_locked: 0,
            other_versions: false,
            failed_files: Vec::new(),
        }
    }
}

/// The bookkeeping at startup. Without a vault no sealed token can ever be opened, so a
/// Dropbox join cut short says at once that it must be linked again.
pub(crate) fn starting_info(session: &Session, remote: &RemoteConfig) -> SyncInfo {
    let mut info = SyncInfo::default();
    if matches!(session, Session::NoVault) && remote.kind == RemoteKind::Dropbox {
        info.phase = SyncPhase::Error(RECONNECT.to_owned());
    }
    info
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
        problem: inner.sync.problem,
        other_versions: inner.sync.other_versions,
        failed_files: inner.sync.failed_files.clone(),
        app_key: inner.remote.app_key.clone(),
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
        problem: None,
        other_versions: false,
        failed_files: Vec::new(),
        app_key: None,
    })
}

/// Tells the UI the sync status.
pub(crate) fn emit_sync(manager: &SessionManager) {
    let status = sync_reply(manager);
    manager.emit(Event::Sync(status));
}

/// While unlocked with Dropbox: seals a freshly linked token, or opens the sealed one.
/// With neither, the status says at once that Dropbox must be connected again.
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
    if inner.token.is_none() {
        inner.sync.phase = SyncPhase::Error(RECONNECT.to_owned());
        inner.sync.problem = None;
    }
}

/// Opens the remote `config` describes.
pub(crate) fn open_remote(
    config: &RemoteConfig,
    token: Option<&RefreshToken>,
) -> Result<Box<dyn Remote + Send>, AppError> {
    open_remote_with(config, token, UreqHttp::new())
}

/// [`open_remote`] over any HTTP client. Dropbox always uses the App key stored with the
/// connection: its token belongs to that app.
pub(crate) fn open_remote_with<H: Http + Send + 'static>(
    config: &RemoteConfig,
    token: Option<&RefreshToken>,
    http: H,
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
                return Err(AppError::invalid(RECONNECT));
            };
            let remote = DropboxRemote::new(http, app_key, token::copy(token));
            Ok(Box::new(remote))
        },
    }
}

/// Counts open conflict copies (pages not trashed, purged or untagged, relationships, marks).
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
    let copies = unlocked.conflicts.len()
        + unlocked.workspace.relations().flagged()
        + unlocked.workspace.marks().open_conflicts();
    u32::try_from(copies).unwrap_or(u32::MAX)
}
