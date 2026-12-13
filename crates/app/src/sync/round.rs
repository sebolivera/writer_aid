//! One sync round: prepare under the lock, run the engine, fold the results back in.

use std::cell::RefCell;
use std::path::Path;
use std::sync::{MutexGuard, PoisonError, TryLockError};

use wa_api::{RemoteKind, SyncPhase, SyncStatus};
use wa_sync::{Remote, SyncError, SyncReport, SyncState, Versioned, sync_once};
use wa_vault::{VaultError, fsx};

use super::guard::{Guarded, Held};
use super::join;
use super::outcome;
use super::rekeyed;
use super::sink::Sink;
use super::{emit_sync, failed_phase, open_remote, problem_of, sync_reply};
use crate::error::AppError;
use crate::files;
use crate::session::{Inner, Session, SessionManager, before_round, emit_session};

/// Background rounds run at least this often while unlocked.
const PERIOD_MS: i64 = 60_000;
/// And this long after the last write, once writing pauses.
const SETTLE_MS: i64 = 5_000;
/// A round that kept a copy or took a conflict file in runs again: the next one uploads
/// that, and only then replaces or deletes what it was made of.
const MAX_PASSES: usize = 4;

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

/// Runs a round, and more while one leaves work for the next; answers the status.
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
    before_round(inner, now);
    let remote = match inner.live.take() {
        Some(remote) => remote,
        None => match open_remote(&inner.remote, inner.token.as_ref()) {
            Ok(remote) => remote,
            Err(err) => {
                inner.sync.phase = failed_phase(&err);
                inner.sync.problem = problem_of(&err);
                return None;
            },
        },
    };
    inner.sync.phase = SyncPhase::Syncing;
    inner.sync.problem = None;
    let pending = pending(inner);
    Some(Job {
        remote,
        pending,
        locks: inner.locks,
    })
}

/// Runs the engine and records the outcome; true if it made conflict copies.
///
/// The remote is kept for the next round only if no lock happened meanwhile, so a
/// Dropbox token never outlives the session it was opened in.
fn execute(manager: &SessionManager, mut job: Job) -> bool {
    let held: Held<'_> = RefCell::new(Some(manager.lock()));
    let outcome = engine(manager, &mut *job.remote, &held);
    let mut guard = held.into_inner().unwrap_or_else(|| manager.lock());
    let changed = outcome::conclude(manager, &mut guard, job.pending, &outcome);
    if guard.locks == job.locks {
        guard.live = Some(job.remote);
    }
    drop(guard);
    if changed {
        emit_session(manager);
    }
    emit_sync(manager);
    outcome.is_ok_and(|report| !report.conflicts.is_empty() || !report.merged.is_empty())
}

/// After a good round: the old folder's stub and its late writes, for the device list.
fn old_folder(manager: &SessionManager, remote: &mut dyn Remote, held: &Held<'_>, good: bool) {
    if !good {
        return;
    }
    let waiting = crate::rekey::after_round(manager, remote);
    let mut held = held.borrow_mut();
    if let Some(open) = held.as_mut().and_then(|i| i.session.unlocked_mut()) {
        open.workspace.devices().set_old_waiting(waiting);
    }
}

/// One `sync_once`, with the lock handed back around every remote call. Once the remote
/// holds the vault, an empty remote is never taken for a first upload again.
fn engine<'m>(
    manager: &'m SessionManager,
    remote: &mut (dyn Remote + Send),
    held: &Held<'m>,
) -> Result<SyncReport, AppError> {
    let mut state = load_state(&manager.paths.sync_state())?;
    let fresh = held
        .borrow()
        .as_ref()
        .is_some_and(|inner| inner.remote.fresh);
    let mut guarded = Guarded::new(remote, &manager.inner, held);
    if rekeyed::blocked(&manager.paths, &mut guarded, manager.fence, seen(held))? {
        return Err(VaultError::Moved.into());
    }
    let mut versioned = Versioned::scoped(&mut guarded, rekeyed::scope(&manager.paths));
    let mut sink = Sink::new(held, manager, fresh);
    let report = sync_once(
        &manager.paths.vault(),
        &mut versioned,
        &mut state,
        &mut sink,
    );
    let others = versioned.others();
    if let Some(inner) = held.borrow_mut().as_mut() {
        inner.sync.other_versions = others;
    }
    let moved = matches!(sink.refusal, Some(AppError::Vault(VaultError::Moved)));
    look_for_rekey(manager, &mut guarded, others && !moved);
    old_folder(manager, &mut guarded, held, report.is_ok());
    match (report, sink.refusal) {
        (Err(SyncError::Refused), Some(AppError::Vault(VaultError::Moved))) => {
            if rekeyed::notice(&manager.paths, &mut guarded, manager.fence)? {
                Err(VaultError::Moved.into())
            } else {
                Err(AppError::unsupported(join::OTHER_FORMAT))
            }
        },
        (Err(SyncError::Refused), Some(why)) => Err(why),
        (Err(SyncError::Vanished), _) => Err(join::vanished(&manager.paths)),
        (Err(err), _) => Err(err.into()),
        (Ok(report), _) => {
            if let Some(inner) = held
                .borrow_mut()
                .as_mut()
                .filter(|inner| inner.remote.fresh)
            {
                let mut config = inner.remote.clone();
                config.fresh = false;
                files::write_json(&manager.paths.remote(), &config)?;
                inner.remote = config;
            }
            Ok(report)
        },
    }
}

/// Whether the last round saw other formats in the place.
fn seen(held: &Held<'_>) -> bool {
    held.borrow()
        .as_ref()
        .is_some_and(|inner| inner.sync.other_versions)
}

/// After a format 2 round that saw other formats: stages a re-key found there, so the
/// next round stops and the writer hears of it.
fn look_for_rekey(manager: &SessionManager, remote: &mut dyn Remote, others: bool) {
    if !others {
        return;
    }
    if let Err(err) = rekeyed::blocked(&manager.paths, remote, manager.fence, true) {
        log::warn!("a re-key elsewhere could not be checked: {err}");
    }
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
    fsx::remove_optional(file).map_err(|source| SyncError::io(file, source))?;
    SyncState::load(file)
}
