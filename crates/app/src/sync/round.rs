//! One sync round: prepare under the lock, run the engine, fold the results back in.

use std::cell::RefCell;
use std::path::Path;
use std::sync::{MutexGuard, PoisonError, TryLockError};

use wa_api::{RemoteKind, SyncPhase, SyncStatus};
use wa_sync::{Remote, SyncError, SyncReport, SyncState, sync_once};
use wa_vault::fsx;

use super::guard::{Guarded, Held};
use super::outcome;
use super::sink::Sink;
use super::{check_remote, emit_sync, failed_phase, open_remote, sync_reply};
use crate::error::AppError;
use crate::session::{Inner, Session, SessionManager, emit_session};

/// Background rounds run at least this often while unlocked.
const PERIOD_MS: i64 = 60_000;
/// And this long after the last write, once writing pauses.
const SETTLE_MS: i64 = 5_000;
/// A round that made conflict copies runs once more, to upload them.
const MAX_PASSES: usize = 2;

/// What a round carries once the session lock is released.
struct Job {
    remote: Box<dyn Remote + Send>,
    pending: u32,
    locks: u64,
}

/// `sync.now`: one round in any session state (a new device joins a vault this way).
pub(crate) fn sync_now(manager: &SessionManager) -> SyncStatus {
    let rounds = manager.rounds();
    round(manager, &rounds)
}

/// The background tick: a round when one is due and the vault is open.
pub(crate) fn tick_sync(manager: &SessionManager) {
    let rounds = match manager.rounds.try_lock() {
        Ok(rounds) => rounds,
        Err(TryLockError::Poisoned(poisoned)) => PoisonError::into_inner(poisoned),
        Err(TryLockError::WouldBlock) => return,
    };
    if round_due(manager) {
        round(manager, &rounds);
    }
}

/// Runs a round, and a second one if the first made conflict copies; answers the status.
///
/// `_rounds` proves the caller holds the round lock.
pub(crate) fn round(manager: &SessionManager, _rounds: &MutexGuard<'_, ()>) -> SyncStatus {
    for _ in 0..MAX_PASSES {
        let Some(job) = prepare(manager) else {
            break;
        };
        emit_sync(manager);
        if !execute(manager, job) {
            break;
        }
    }
    sync_reply(manager)
}

/// Whether the background tick should sync now.
fn round_due(manager: &SessionManager) -> bool {
    let inner = manager.lock();
    let open = matches!(inner.session, Session::Unlocked(_));
    if inner.remote.kind == RemoteKind::None || !open {
        return false;
    }
    let Some(last) = inner.sync.last_round else {
        return true;
    };
    let now = manager.clock.now().millis();
    let wrote_since = inner
        .sync
        .last_write
        .filter(|write| write.millis() >= last.millis());
    now.saturating_sub(last.millis()) >= PERIOD_MS
        || wrote_since.is_some_and(|write| now.saturating_sub(write.millis()) >= SETTLE_MS)
}

/// Takes or opens the remote and marks the round as started.
fn prepare(manager: &SessionManager) -> Option<Job> {
    let now = manager.clock.now();
    let mut guard = manager.lock();
    let inner = &mut *guard;
    if inner.remote.kind == RemoteKind::None {
        return None;
    }
    inner.sync.last_round = Some(now);
    let remote = match inner
        .session
        .unlocked_mut()
        .and_then(|open| open.live.take())
    {
        Some(remote) => remote,
        None => match open_remote(&inner.remote, inner.token.as_ref()) {
            Ok(remote) => remote,
            Err(err) => {
                inner.sync.phase = failed_phase(&err);
                return None;
            },
        },
    };
    inner.sync.phase = SyncPhase::Syncing;
    let pending = pending(inner);
    Some(Job {
        remote,
        pending,
        locks: inner.locks,
    })
}

/// Runs the engine and records the outcome; true if it made conflict copies.
///
/// The remote goes back to the open vault only if no lock happened meanwhile, so a
/// Dropbox token never outlives the session it was opened in.
fn execute(manager: &SessionManager, mut job: Job) -> bool {
    let held: Held<'_> = RefCell::new(Some(manager.lock()));
    let outcome = engine(manager, &mut *job.remote, &held);
    let mut guard = held.into_inner().unwrap_or_else(|| manager.lock());
    let changed = outcome::conclude(manager, &mut guard, job.pending, &outcome);
    let same_session = guard.locks == job.locks;
    if let Some(open) = guard.session.unlocked_mut().filter(|_| same_session) {
        open.live = Some(job.remote);
    }
    drop(guard);
    if changed {
        emit_session(manager);
    }
    emit_sync(manager);
    outcome.is_ok_and(|report| !report.conflicts.is_empty())
}

/// One `sync_once`, with the lock handed back around every remote call.
fn engine<'m>(
    manager: &'m SessionManager,
    remote: &mut (dyn Remote + Send),
    held: &Held<'m>,
) -> Result<SyncReport, AppError> {
    let mut state = load_state(&manager.paths.sync_state())?;
    let mut guarded = Guarded::new(remote, &manager.inner, held);
    check_remote(&mut guarded, &manager.paths.vault(), manager.fence)?;
    let mut sink = Sink::new(held, &manager.paths, &manager.clock);
    let report = sync_once(&manager.paths.vault(), &mut guarded, &mut state, &mut sink);
    guarded.settle();
    report.map_err(AppError::from)
}

/// Writes not uploaded yet, wherever they are counted now.
fn pending(inner: &mut Inner) -> u32 {
    match inner.session.unlocked_mut() {
        Some(open) => open.workspace.store().pending(),
        None => inner.sync.pending_locked,
    }
}

/// The sync state; a damaged one is replaced by an empty one, which never deletes a file.
fn load_state(file: &Path) -> Result<SyncState, SyncError> {
    let loaded = SyncState::load(file);
    if !matches!(loaded, Err(SyncError::State(_))) {
        return loaded;
    }
    log::warn!("the sync state was damaged: comparing everything again");
    fsx::remove_optional(file).map_err(|source| SyncError::Io {
        path: file.to_path_buf(),
        source,
    })?;
    SyncState::load(file)
}
