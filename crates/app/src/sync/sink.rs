//! The conflict sink: the remote side of a clash is kept before ours replaces it.

use std::io;
use std::path::PathBuf;

use wa_domain::{Id, PageRecord, Timestamp};
use wa_sync::{ConflictSink, SyncError};
use wa_vault::{ObjectKind, fsx};

use super::guard::Held;
use super::peek;
use crate::clock::Clock;
use crate::error::AppError;
use crate::load::Object;
use crate::paths::Paths;
use crate::session::{Inner, Session, Unlocked};

/// Keeps "theirs" for good before returning, as the engine requires.
///
/// A page becomes a conflict copy through the workspace (encrypted, written at once). Other
/// objects, and pages this vault cannot read, are kept encrypted in `local/conflicts/`.
pub(crate) struct Sink<'a, 'm> {
    held: &'a Held<'m>,
    paths: &'a Paths,
    clock: &'a Clock,
}

impl<'a, 'm> Sink<'a, 'm> {
    /// A sink using the session lock in `held`.
    pub(crate) const fn new(held: &'a Held<'m>, paths: &'a Paths, clock: &'a Clock) -> Self {
        Self { held, paths, clock }
    }
}

impl ConflictSink for Sink<'_, '_> {
    fn on_conflict(&mut self, path: &str, theirs: &[u8]) -> Result<(), SyncError> {
        let mut slot = self.held.borrow_mut();
        let Some(guard) = slot.as_mut() else {
            return Err(refused(path, "the session lock is not held"));
        };
        let inner: &mut Inner = guard;
        let Session::Unlocked(unlocked) = &mut inner.session else {
            return Err(refused(path, "the vault is locked"));
        };
        let now = self.clock.now();
        match keep(unlocked, self.paths, path, theirs, now) {
            Ok(added) => {
                if added {
                    inner.sync.last_write = Some(now);
                }
                Ok(())
            },
            Err(err) => {
                log::warn!("a conflicting version could not be kept: {err}");
                Err(refused(path, "the conflict copy could not be saved"))
            },
        }
    }
}

/// Stores `theirs`; true if it became a conflict-copy page.
fn keep(
    unlocked: &mut Unlocked,
    paths: &Paths,
    path: &str,
    theirs: &[u8],
    now: Timestamp,
) -> Result<bool, AppError> {
    let Some(object) = Object::parse(path) else {
        return Ok(false);
    };
    if object.kind != ObjectKind::Page {
        stash(paths, object, theirs, now)?;
        return Ok(false);
    }
    let vault = unlocked.workspace.store().shared();
    let plain = peek::open_theirs(&vault, object, theirs)?;
    match plain.and_then(|bytes| serde_json::from_slice::<PageRecord>(&bytes).ok()) {
        Some(PageRecord::Live(page)) => {
            let copy = unlocked.workspace.add_conflict_copy(*page, now)?;
            unlocked.conflicts.insert(copy);
            log::info!("sync kept the other side of a conflict as a conflict copy");
            Ok(true)
        },
        Some(PageRecord::Gone(_)) => Ok(false),
        None => {
            stash(paths, object, theirs, now)?;
            Ok(false)
        },
    }
}

/// Keeps an encrypted version for a human to inspect.
fn stash(paths: &Paths, object: Object, theirs: &[u8], now: Timestamp) -> Result<(), AppError> {
    let (folder, _name) = object.parts();
    let id = Id::<()>::from_bytes(object.id);
    let file = paths
        .kept()
        .join(format!("{folder}-{id}-{}.wa", now.millis()));
    fsx::write_atomic(&file, theirs)?;
    log::warn!("sync kept an unreadable remote version in local/conflicts");
    Ok(())
}

/// The error that stops the round before the remote copy is touched.
fn refused(path: &str, reason: &str) -> SyncError {
    SyncError::Io {
        path: PathBuf::from(path),
        source: io::Error::other(reason.to_owned()),
    }
}
