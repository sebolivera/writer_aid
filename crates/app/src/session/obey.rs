//! Another device asked this one to lock (ADR 0020): answer, sync, then lock.
//!
//! The UI hears `lock_asked_by`, saves the open text and sends `vault.lock`, which obeys.
//! Without an answer from the UI within [`GRACE_MS`], the auto-lock timer obeys alone:
//! text the editor had not saved yet stays in the UI and is saved after the next unlock.

use wa_api::SyncPhase;
use wa_domain::Timestamp;

use super::{Inner, SessionManager, vault};
use crate::sync;

/// How long the UI has to save open text before the device obeys without it.
pub(crate) const GRACE_MS: i64 = 30_000;

/// A request to lock that this session will obey.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Obey {
    /// When this device noticed it.
    pub(crate) since: Timestamp,
    /// The asking device's name, for the UI.
    pub(crate) by: String,
}

/// Before a sync round, so the write leaves with it: keeps this device visible to the
/// others (`note_seen`), and answers a request made before this session unlocked, without
/// locking: the device was locked then, or the writer unlocked it since.
pub(crate) fn before_round(inner: &mut Inner, now: Timestamp) {
    let Some(open) = inner.session.unlocked_mut() else {
        return;
    };
    let mut wrote = match open.workspace.devices().note_seen(now) {
        Ok(wrote) => wrote,
        Err(err) => {
            log::warn!("this device's state could not be written: {err}");
            false
        },
    };
    if let Some((due, _by)) = open.workspace.devices().lock_due()
        && due.at <= open.opened
    {
        match open.workspace.devices().answer_lock(due.order, now) {
            Ok(()) => {
                wrote = true;
                log::info!("answered a request to lock made before this unlock");
            },
            Err(err) => log::warn!("a request to lock could not be answered: {err}"),
        }
    }
    if wrote {
        inner.sync.last_write = Some(now);
    }
}

/// After a sync round: notices a request made while this session was open. True if the
/// UI should hear of it.
pub(crate) fn notice(inner: &mut Inner, now: Timestamp) -> bool {
    let Some(open) = inner.session.unlocked_mut() else {
        return false;
    };
    let Some((due, by)) = open.workspace.devices().lock_due() else {
        return false;
    };
    if due.at <= open.opened || inner.obey.is_some() {
        return false;
    }
    inner.obey = Some(Obey { since: now, by });
    log::info!("another device asked this one to lock");
    true
}

/// Obeys the pending request: answers it in this device's own file, syncs so the answer
/// and every saved change leave, then locks, even if that round failed. False if no
/// request was pending.
pub(crate) fn obey(manager: &SessionManager) -> bool {
    let now = manager.clock.now();
    {
        let mut guard = manager.lock();
        let inner = &mut *guard;
        if inner.obey.is_none() {
            return false;
        }
        let open = inner.session.unlocked_mut();
        if let Some((open, (due, _by))) = open.and_then(|open| {
            let due = open.workspace.devices().lock_due()?;
            Some((open, due))
        }) {
            match open.workspace.devices().answer_lock(due.order, now) {
                Ok(()) => inner.sync.last_write = Some(now),
                Err(err) => log::warn!("a request to lock could not be answered: {err}"),
            }
        }
    }
    let status = sync::sync_now(manager);
    if status.phase != SyncPhase::Idle {
        log::warn!("the answer to a request to lock waits for the next sync");
    }
    vault::lock_now(manager);
    log::info!("locked at another device's request");
    true
}

/// Whether the UI had its time to save open text and did not answer.
pub(crate) fn overdue(inner: &Inner, now: Timestamp) -> bool {
    inner
        .obey
        .as_ref()
        .is_some_and(|obey| now.millis().saturating_sub(obey.since.millis()) >= GRACE_MS)
}
