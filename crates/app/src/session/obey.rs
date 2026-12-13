//! Another device asked this one to lock (ADR 0020): send every change, answer, lock.
//!
//! The UI hears `lock_asked_by`, saves the open text and sends `vault.lock`, which obeys.
//! Without an answer from the UI within [`GRACE_MS`], the auto-lock timer obeys alone:
//! text the editor had not saved yet stays in the UI and is saved after the next unlock.
//!
//! Which requests came before this session opened is told by sync rounds, never by
//! comparing clocks: those already here at unlock or brought by its first round.

use wa_domain::{LockOrder, Timestamp};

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
    /// Which request.
    pub(crate) order: LockOrder,
}

/// The requests to lock made before this session opened, as far as sync rounds tell.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Floor {
    /// Whether a round succeeded since unlock; until then every request is older.
    synced: bool,
    /// The highest request due after that first round: it and those below are older.
    old: Option<LockOrder>,
}

impl Floor {
    fn is_old(self, order: LockOrder) -> bool {
        !self.synced || self.old.is_some_and(|old| order <= old)
    }
}

/// Before a sync round, so the write leaves with it: keeps this device visible to the
/// others (`note_seen`), and answers a request made before this session opened without
/// locking, saying so: the device was locked then, or the writer unlocked it since.
pub(crate) fn before_round(inner: &mut Inner, now: Timestamp) {
    let owed = inner.owed;
    let Some(open) = inner.session.unlocked_mut() else {
        return;
    };
    let mut wrote = open
        .workspace
        .devices()
        .note_seen(now)
        .unwrap_or_else(|err| {
            log::warn!("this device's state could not be written: {err}");
            false
        });
    if let Some((due, _by)) = open.workspace.devices().lock_due()
        && open.floor.is_old(due.order)
        && owed != Some(due.order)
    {
        match open.workspace.devices().answer_lock(due.order, true, now) {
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

/// After a successful round: answers a request obeyed before its changes had left, once
/// none waits, and notices a request made while this session was open. True if the UI
/// should hear of it.
pub(crate) fn notice(inner: &mut Inner, now: Timestamp) -> bool {
    let Some(open) = inner.session.unlocked_mut() else {
        return false;
    };
    if let Some(order) = inner.owed
        && open.workspace.store().pending() == 0
    {
        inner.owed = None;
        match open.workspace.devices().answer_lock(order, false, now) {
            Ok(()) => inner.sync.last_write = Some(now),
            Err(err) => log::warn!("a request to lock could not be answered: {err}"),
        }
    }
    let due = open.workspace.devices().lock_due();
    if !open.floor.synced {
        open.floor = Floor {
            synced: true,
            old: due.map(|(due, _by)| due.order),
        };
        return false;
    }
    let Some((due, by)) = due else {
        return false;
    };
    let known = inner.obey.is_some() || inner.owed == Some(due.order);
    if open.floor.is_old(due.order) || known {
        return false;
    }
    inner.obey = Some(Obey {
        since: now,
        by,
        order: due.order,
    });
    log::info!("another device asked this one to lock");
    true
}

/// Obeys the pending request: sends every saved change; the round that sends them all
/// answers it in this device's own file (see [`notice`]), and a second round sends the
/// answer. Then locks, even if the changes could not all leave: the answer then waits for
/// the next round that sends them. False if nothing was pending.
pub(crate) fn obey(manager: &SessionManager) -> bool {
    let order = {
        let mut inner = manager.lock();
        let Some(obey) = inner.obey.take() else {
            return false;
        };
        inner.owed = Some(obey.order);
        obey.order
    };
    sync::sync_now(manager);
    let owed = manager.lock().owed;
    if owed == Some(order) {
        log::warn!("the answer to a request to lock waits for the next sync");
    } else {
        sync::sync_now(manager);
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
