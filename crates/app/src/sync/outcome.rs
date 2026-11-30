//! What a finished sync round leaves behind: status, pending count, reloads, messages.

use std::sync::Arc;

use wa_api::SyncPhase;
use wa_sync::SyncReport;
use wa_vault::{HEADER_FILE, Vault};

use super::failed_phase;
use crate::error::AppError;
use crate::session::{Inner, Session, SessionManager, lock_inner};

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
            inner.sync.last_success = Some(manager.clock.now());
            mark_synced(inner, synced_writes(report, pending_at_start));
            if !report.deleted_local.is_empty() {
                rebuild(inner);
            }
            let header = report.header_overwritten
                || report.downloaded.iter().any(|path| path == HEADER_FILE);
            if header {
                changed = refresh_header(manager, inner);
            }
            log_report(report);
        },
        Err(err) => {
            inner.sync.phase = failed_phase(err);
            log::warn!("sync failed: {err}");
        },
    }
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
    let sent = report
        .uploaded
        .len()
        .saturating_add(report.deleted_remote.len());
    pending_at_start.min(u32::try_from(sent).unwrap_or(u32::MAX))
}

/// Forgets `count` uploaded writes, wherever they are counted now.
fn mark_synced(inner: &mut Inner, count: u32) {
    match inner.session.unlocked_mut() {
        Some(open) => open.workspace.store_mut().synced(count),
        None => inner.sync.pending_locked = inner.sync.pending_locked.saturating_sub(count),
    }
}

/// Rebuilds the workspace from disk after sync deleted files.
fn rebuild(inner: &mut Inner) {
    let device = inner.device.clone();
    if let Some(open) = inner.session.unlocked_mut()
        && let Err(err) = open.reload(&device)
    {
        log::warn!("the workspace could not be reloaded after sync: {err}");
    }
}

/// Sync replaced `vault.json` (a passphrase changed on another device): the open vault
/// takes the new header in, or locks when it no longer fits its key or this build.
/// True if a vault was open.
fn refresh_header(manager: &SessionManager, inner: &mut Inner) -> bool {
    let device = inner.device.clone();
    let Some(open) = inner.session.unlocked_mut() else {
        return false;
    };
    let fresh = open
        .vault()
        .reread_header()
        .map_err(AppError::from)
        .and_then(|vault| {
            manager.fence.check(vault.profile())?;
            open.replace_vault(Arc::new(vault), &device)
        });
    match fresh {
        Ok(()) => log::info!("the vault header changed on another device and was reloaded"),
        Err(err) => {
            log::warn!("the synced vault header does not fit the open vault ({err}): locking");
            lock_inner(inner);
        },
    }
    true
}

fn log_report(report: &SyncReport) {
    log::info!(
        "sync: {} up, {} down, {} deleted here, {} deleted there, {} conflicts, {} for later",
        report.uploaded.len(),
        report.downloaded.len(),
        report.deleted_local.len(),
        report.deleted_remote.len(),
        report.conflicts.len(),
        report.skipped.len()
    );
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
