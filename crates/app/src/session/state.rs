//! Status, settings, activity and auto-lock, and the calls that go to the workspace.

use std::path::PathBuf;

use serde_json::Value;
use wa_api::{
    ApiError, ExportBackup, ExportToFolder, ExportedFiles, ImportFiles, ImportFromFolder,
    ImportReport, Request, SessionStatus, Settings,
};
use wa_domain::Timestamp;
use wa_vault::{Profile, Vault};

use super::{Event, Inner, Session, SessionManager, vault};
use crate::error::AppError;
use crate::export;
use crate::files;
use crate::import;
use crate::sync;
use crate::typed_path::{absolute, is_within};

const MINUTE_MS: i64 = 60_000;
/// How long the app may stay in the background (mobile) before it locks.
const AWAY_MS: i64 = 60_000;
/// Quick lock (`Settings::quick_lock`): idle time before locking; the background locks at once.
const QUICK_MS: i64 = 30_000;

/// `session.status`: what the UI may show before unlocking.
pub(crate) fn status(manager: &SessionManager) -> SessionStatus {
    let mut inner = manager.lock();
    status_of(manager, &mut inner)
}

/// The status, from state already locked.
pub(crate) fn status_of(manager: &SessionManager, inner: &mut Inner) -> SessionStatus {
    let profile = match &inner.session {
        Session::Unlocked(unlocked) => Some(unlocked.vault().profile()),
        Session::Locked | Session::NoVault => Vault::read_header(&manager.paths.vault())
            .ok()
            .map(|header| header.profile()),
    };
    SessionStatus {
        state: inner.session.state(),
        synthetic: profile.unwrap_or_else(|| manager.fence.profile()) == Profile::Synthetic,
        device_name: inner.device.name.clone(),
        sync: sync::sync_status_of(manager, inner),
        lock_asked_by: inner.obey.as_ref().map(|obey| obey.by.clone()),
        rekeyed: sync::rekeyed::staged(&manager.paths).map(|header| header.created()),
    }
}

/// Tells the UI the session status.
pub(crate) fn emit_session(manager: &SessionManager) {
    let status = status(manager);
    manager.emit(Event::Session(status));
}

/// `settings.get`.
pub(crate) fn settings(manager: &SessionManager) -> Settings {
    manager.lock().settings.clone()
}

/// `settings.set`: checks and saves this device's preferences.
pub(crate) fn set_settings(manager: &SessionManager, settings: Settings) -> Result<(), AppError> {
    if !(10..=40).contains(&settings.editor.font_size) {
        return Err(AppError::invalid(
            "the editor text size must be between 10 and 40",
        ));
    }
    if !(1..=60).contains(&settings.auto_lock_minutes) {
        return Err(AppError::invalid(
            "auto-lock waits between 1 and 60 minutes",
        ));
    }
    let mut inner = manager.lock();
    files::write_json(&manager.paths.settings(), &settings)?;
    inner.settings = settings;
    Ok(())
}

/// Records activity now.
pub(crate) fn touch(manager: &SessionManager) {
    let now = manager.clock.now();
    manager.lock().activity = now;
}

/// Locks after `auto_lock_minutes` without calls, or a minute in the background (quick
/// lock: 30 seconds, or as soon as it is in the background); obeys a request to lock the UI
/// left unanswered; also drops an expired Dropbox sign-in.
pub(crate) fn check_idle(manager: &SessionManager) {
    idle(manager, true);
}

/// [`check_idle`] that returns at once (the app's main thread): a request to lock the
/// UI left unanswered waits for the timer thread, since obeying syncs.
#[cfg(any(mobile, test))]
pub(crate) fn check_idle_now(manager: &SessionManager) {
    idle(manager, false);
}

fn idle(manager: &SessionManager, may_sync: bool) {
    let now = manager.clock.now();
    let (locked, overdue) = {
        let mut inner = manager.lock();
        sync::expire_login(&mut inner, now);
        let overdue = super::obey::overdue(&inner, now);
        (
            !overdue && expired(&mut inner, now) && vault::lock_inner(&mut inner),
            overdue,
        )
    };
    if overdue {
        if may_sync {
            super::obey::obey(manager);
        }
    } else if locked {
        emit_session(manager);
    }
}

/// Every content call: answered by the workspace while unlocked.
pub(crate) fn workspace_call(
    manager: &SessionManager,
    request: &Request,
) -> Result<Value, ApiError> {
    let now = manager.clock.now();
    let mut guard = manager.lock();
    let inner = &mut *guard;
    let unlocked = match &mut inner.session {
        Session::Unlocked(unlocked) => unlocked,
        Session::Locked => return Err(ApiError::Locked),
        Session::NoVault => return Err(ApiError::NoVault),
    };
    let before = unlocked.workspace.store().pending();
    let reply = unlocked.workspace.handle(request, now);
    let copies = unlocked.workspace.take_copies();
    unlocked.conflicts.extend(copies);
    if unlocked.workspace.store().pending() != before {
        inner.sync.last_write = Some(now);
    }
    reply
}

/// `export.to_folder`: writes the backup export as plain files; answers the file count.
///
/// Never into the app's data or the sync folder, where plain text would spread.
pub(crate) fn export_to_folder(
    manager: &SessionManager,
    call: &ExportToFolder,
) -> Result<u32, AppError> {
    let folder = outside_path(manager, &call.path)?;
    let sync_folder = manager.lock().remote.folder.clone();
    if sync_folder.is_some_and(|sync| is_within(&folder, &export::resolved(&sync))) {
        return Err(AppError::invalid("choose a folder outside the sync folder"));
    }
    let request = Request::new(&ExportBackup {
        scope: call.scope.clone(),
    })?;
    let reply = workspace_call(manager, &request)?;
    let exported: ExportedFiles =
        serde_json::from_value(reply).map_err(|_err| AppError::Malformed)?;
    let written = export::write_folder(&folder, &exported.files, &call.scope)?;
    log::info!("exported {written} files as plain text");
    Ok(written)
}

/// `import.from_folder`: reads an export folder and adds its pages as new pages.
pub(crate) fn import_from_folder(
    manager: &SessionManager,
    call: &ImportFromFolder,
) -> Result<ImportReport, AppError> {
    let folder = outside_path(manager, &call.path)?;
    let read = import::read_folder(&folder)?;
    let request = Request::new(&ImportFiles {
        files: read.files,
        parent: call.parent,
    })?;
    let reply = workspace_call(manager, &request)?;
    let mut report: ImportReport =
        serde_json::from_value(reply).map_err(|_err| AppError::Malformed)?;
    report.skipped.extend(read.skipped);
    report.skipped.sort_by(|a, b| a.file.cmp(&b.file));
    log::info!(
        "imported {} pages and {} snapshots; {} files skipped",
        report.pages,
        report.snapshots,
        report.skipped.len()
    );
    Ok(report)
}

/// An absolute folder outside the app's own data folder, with `~`, links and `..` resolved.
pub(crate) fn outside_path(manager: &SessionManager, path: &str) -> Result<PathBuf, AppError> {
    let folder = absolute(path, std::env::home_dir().as_deref())?;
    let folder = export::resolved(&folder);
    let app = export::resolved(manager.paths.app());
    if is_within(&folder, &app) || is_within(&folder, manager.paths.root()) {
        return Err(AppError::invalid(
            "choose a folder outside the app's own data",
        ));
    }
    Ok(folder)
}

/// Whether the session should lock at `now`.
fn expired(inner: &mut Inner, now: Timestamp) -> bool {
    if now < inner.activity {
        inner.activity = now;
    }
    let idle = now.millis().saturating_sub(inner.activity.millis());
    let quick = inner.settings.quick_lock;
    let limit = if quick {
        QUICK_MS
    } else {
        i64::from(inner.settings.auto_lock_minutes).saturating_mul(MINUTE_MS)
    };
    let away = inner
        .background
        .is_some_and(|since| quick || now.millis().saturating_sub(since.millis()) > AWAY_MS);
    (limit > 0 && idle >= limit) || away
}
