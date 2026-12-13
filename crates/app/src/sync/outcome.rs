//! What a finished sync round leaves behind: status, pending count, reloads, messages.

use std::sync::Arc;

use wa_api::{ApiError, SyncPhase, SyncProblem};
use wa_sync::{SyncError, SyncReport};
use wa_vault::{Vault, VaultError};

use super::{import_kept, rekeyed};
use crate::error::{AppError, sync_reason};
use crate::session::{Inner, Session, SessionManager, import_stale, lock_inner, notice};

/// Records the outcome; true if the session changed (a vault arrived on a device that had
/// none, or `vault.json` changed under the open vault) and the UI should hear it.
pub(super) fn conclude(
    manager: &SessionManager,
    inner: &mut Inner,
    pending_at_start: u32,
    outcome: &Result<SyncReport, AppError>,
) -> bool {
    let mut changed = false;
    match outcome {
        Ok(report) => {
            inner.sync.phase = SyncPhase::Idle;
            inner.sync.problem = None;
            inner.sync.last_success = Some(manager.clock.now());
            inner.sync.failed_files.clone_from(&report.failed);
            mark_synced(inner, synced_writes(report, pending_at_start));
            if report.header_changed {
                changed = refresh_header(manager, inner);
            }
            changed |= notice(inner, manager.clock.now());
            if report.failed.is_empty() {
                import_stale(inner, &manager.paths);
            }
            log_report(report);
        },
        Err(err) => {
            inner.sync.phase = failed_phase(err);
            inner.sync.problem = problem_of(err);
            log::warn!("sync failed: {err}");
            let moved = matches!(err, AppError::Vault(VaultError::Moved));
            if moved && rekeyed::staged(&manager.paths).is_some() && lock_inner(inner) {
                log::info!("locked: the vault was re-keyed on another device");
                changed = true;
            }
        },
    }
    import_kept(inner, &manager.paths, manager.clock.now());
    let arrived =
        matches!(inner.session, Session::NoVault) && Vault::exists(&manager.paths.vault());
    if arrived {
        inner.session = Session::Locked;
        log::info!("a vault arrived from the remote");
    }
    changed || arrived
}

/// How many of the writes pending at the start of the round it took care of.
///
/// All of them when nothing was left for later; otherwise only one per file sent, since
/// a skipped file still holds a write (several writes to one file make one upload).
pub(super) fn synced_writes(report: &SyncReport, pending_at_start: u32) -> u32 {
    if report.skipped.is_empty() {
        return pending_at_start;
    }
    let sent = report.uploaded.len();
    pending_at_start.min(u32::try_from(sent).unwrap_or(u32::MAX))
}

/// Forgets `count` uploaded writes, wherever they are counted now.
fn mark_synced(inner: &mut Inner, count: u32) {
    match inner.session.unlocked_mut() {
        Some(open) => open.workspace.store_mut().synced(count),
        None => inner.sync.pending_locked = inner.sync.pending_locked.saturating_sub(count),
    }
}

/// Sync replaced `vault.json` (a passphrase changed on another device): the open vault
/// takes the new header in, or locks when it no longer fits its key or this build. The
/// workspace stays: it knows which texts the editor may still have open.
/// True if a vault was open.
fn refresh_header(manager: &SessionManager, inner: &mut Inner) -> bool {
    let Some(open) = inner.session.unlocked_mut() else {
        return false;
    };
    let fresh = open
        .vault()
        .reread_header()
        .map_err(AppError::from)
        .and_then(|vault| {
            manager.fence.check(vault.profile())?;
            Ok(vault)
        });
    match fresh {
        Ok(vault) => {
            open.workspace.store_mut().use_vault(Arc::new(vault));
            log::info!("the vault header changed on another device and was reloaded");
        },
        Err(err) => {
            log::warn!("the synced vault header does not fit the open vault ({err}): locking");
            lock_inner(inner);
        },
    }
    true
}

fn log_report(report: &SyncReport) {
    log::info!(
        "sync: {} up, {} down, {} conflicts, {} for later, {} unreadable",
        report.uploaded.len(),
        report.downloaded.len(),
        report.conflicts.len(),
        report.skipped.len(),
        report.failed.len()
    );
}

/// What a failed round is about, told by the kind of error and never by its wording.
pub(crate) const fn problem_of(err: &AppError) -> Option<SyncProblem> {
    if matches!(err, AppError::Sync(SyncError::Vanished)) {
        Some(SyncProblem::LocationMissing)
    } else {
        None
    }
}

/// The phase a failed round leaves behind.
pub(crate) fn failed_phase(err: &AppError) -> SyncPhase {
    match err {
        AppError::Sync(SyncError::Offline(_)) => SyncPhase::Offline,
        AppError::Sync(sync) => SyncPhase::Error(sync_reason(sync).to_owned()),
        AppError::Api(ApiError::Invalid(reason) | ApiError::Unsupported(reason)) => {
            SyncPhase::Error(reason.clone())
        },
        AppError::Api(api) => SyncPhase::Error(api.to_string()),
        AppError::Vault(_) | AppError::Io(_) | AppError::Malformed => {
            SyncPhase::Error(err.to_string())
        },
    }
}

#[cfg(test)]
mod tests {
    use wa_sync::SyncReport;

    use super::synced_writes;

    #[test]
    fn only_what_was_sent_counts_when_files_were_left_for_later() {
        let mut report = SyncReport::default();
        assert_eq!(synced_writes(&report, 7), 7, "nothing left: all done");
        report.uploaded = vec!["pages/a.wa".to_owned()];
        report.skipped = vec!["pages/b.wa".to_owned()];
        assert_eq!(synced_writes(&report, 7), 1, "one file sent, one left");
        assert_eq!(synced_writes(&report, 0), 0, "never below zero");
    }
}
