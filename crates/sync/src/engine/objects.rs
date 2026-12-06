//! Every object of a round, one path at a time: a path that fails, or that the deadline
//! does not reach, waits for a later round while the others go on.

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::time::Instant;

use super::{Round, reconcile, shadow, skip};
use crate::error::SyncError;
use crate::layout;
use crate::remote::RemoteEntry;

/// What the remote listed.
pub(super) struct Listing {
    /// Readable synced files by path.
    pub(super) files: BTreeMap<String, RemoteEntry>,
    /// Conflict files, with the path each one shadows.
    pub(super) shadows: Vec<(String, RemoteEntry)>,
    /// Synced files and conflict files it could not read.
    pub(super) failed: Vec<String>,
}

/// Sorts a listing. An unreadable `vault.json` stops the round: nothing can be checked.
pub(super) fn split(entries: Vec<RemoteEntry>) -> Result<Listing, SyncError> {
    let mut listing = Listing {
        files: BTreeMap::new(),
        shadows: Vec::new(),
        failed: Vec::new(),
    };
    for entry in entries {
        let shadowed = layout::shadowed(&entry.path);
        let known = layout::is_synced(&entry.path) || shadowed.is_some();
        if entry.unreadable && entry.path == layout::HEADER {
            let source = io::Error::from(io::ErrorKind::PermissionDenied);
            let path = layout::HEADER.to_owned();
            return Err(SyncError::Io { path, source });
        }
        if entry.unreadable && known {
            listing.failed.push(entry.path);
        } else if layout::is_synced(&entry.path) {
            listing.files.insert(entry.path.clone(), entry);
        } else if let Some(original) = shadowed.filter(|_| !entry.unreadable) {
            listing.shadows.push((original, entry));
        }
    }
    Ok(listing)
}

/// Leaves `path` alone this round and names it as failed.
pub(super) fn fail(round: &mut Round<'_>, path: &str) {
    if !round.report.failed.iter().any(|known| known == path) {
        round.report.failed.push(path.to_owned());
        skip(round, path);
    }
}

/// Reconciles every object known here, there or in the base. What one side lacks goes
/// first: a conflict copy reaches the remote before the version it was made of is replaced.
pub(super) fn objects(
    round: &mut Round<'_>,
    local: &BTreeMap<String, String>,
    remote: &BTreeMap<String, RemoteEntry>,
) -> Result<(), SyncError> {
    let mut paths: BTreeSet<String> = local.keys().chain(remote.keys()).cloned().collect();
    paths.extend(
        round
            .state
            .paths()
            .filter(|path| layout::is_synced(path))
            .map(str::to_owned),
    );
    paths.remove(layout::HEADER);
    for failed in &round.report.failed {
        paths.remove(failed);
    }
    let (shared, lacking): (Vec<&String>, Vec<&String>) = paths
        .iter()
        .partition(|path| local.contains_key(*path) && remote.contains_key(*path));
    for path in lacking.into_iter().chain(shared) {
        let scanned = local.get(path).map(String::as_str);
        let entry = remote.get(path);
        one(round, path, None, |round| {
            reconcile(round, path, scanned, entry)
        })?;
    }
    Ok(())
}

/// Takes in the conflict files of sync tools. Those of an original that failed wait, and
/// a failure about their original is that original's alone.
pub(super) fn shadows(
    round: &mut Round<'_>,
    shadows: &[(String, RemoteEntry)],
) -> Result<(), SyncError> {
    for (original, entry) in shadows {
        if round.report.failed.contains(original) {
            skip(round, &entry.path);
            continue;
        }
        one(round, &entry.path, Some(original), |round| {
            shadow::absorb(round, original, entry)
        })?;
    }
    Ok(())
}

/// Runs `step` for `path` unless the deadline passed. A failure of that one file, or of the
/// `original` it is a copy of, only leaves them for later.
fn one(
    round: &mut Round<'_>,
    path: &str,
    original: Option<&str>,
    step: impl FnOnce(&mut Round<'_>) -> Result<(), SyncError>,
) -> Result<(), SyncError> {
    if Instant::now() >= round.deadline {
        skip(round, path);
        return Ok(());
    }
    let Err(err) = step(round) else {
        return Ok(());
    };
    let about = [Some(path), original]
        .into_iter()
        .flatten()
        .find(|it| only_this(&err, it));
    let Some(failed) = about else {
        return Err(err);
    };
    fail(round, failed);
    if failed != path {
        skip(round, path);
    }
    Ok(())
}

/// Whether `err` is about the file `path` alone: it cannot be read or written here, or the
/// remote refuses to give it.
pub(super) fn only_this(err: &SyncError, path: &str) -> bool {
    if let SyncError::Io {
        path: name,
        source: _source,
    } = err
    {
        return path.rsplit('/').next() == Some(name.as_str());
    }
    matches!(err, SyncError::Unreadable { path: failed, reason: _reason } if failed == path)
}
