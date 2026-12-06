//! One sync round: compare each path's local hash, remote revision and recorded base.
//!
//! **A missing file is never proof of a deletion** (ADR 0012): it is restored from the side
//! that has it. Pages are deleted by a tombstone, which is an ordinary changed file.

mod header;
mod merge;
mod objects;
mod plan;
mod shadow;
mod sink;
mod steps;

#[cfg(test)]
mod blocked_tests;
#[cfg(test)]
mod failed_tests;
#[cfg(test)]
mod fault_tests;
#[cfg(test)]
mod header_tests;
#[cfg(test)]
mod model;
#[cfg(test)]
mod model_harm;
#[cfg(test)]
mod model_remote;
#[cfg(test)]
mod model_texts;
#[cfg(test)]
mod model_world;
#[cfg(test)]
mod order_tests;
#[cfg(test)]
mod race_tests;
#[cfg(test)]
mod shadow_tests;
#[cfg(test)]
mod tests;

use std::path::Path;
use std::time::{Duration, Instant};

pub use self::sink::{ConflictSink, Content};
use crate::encode::content_hash;
use crate::error::SyncError;
use crate::layout;
use crate::local;
use crate::remote::{Remote, RemoteEntry};
use crate::state::SyncState;

/// What one round changed. Every entry is a vault-relative path.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SyncReport {
    /// Uploaded to the remote.
    pub uploaded: Vec<String>,
    /// Downloaded into the working copy.
    pub downloaded: Vec<String>,
    /// Paths where one version went to [`ConflictSink::keep`].
    pub conflicts: Vec<String>,
    /// Left for a later round: a side changed meanwhile, or the key is needed.
    pub skipped: Vec<String>,
    /// Taken over from a conflict file, to be uploaded by the next round.
    pub merged: Vec<String>,
    /// `vault.json` in the working copy was installed, replaced or merged.
    pub header_changed: bool,
    /// Could not be read or written on one side; left as they are, and also in `skipped`.
    pub failed: Vec<String>,
}

impl SyncReport {
    /// True when the round changed nothing and left nothing for later.
    pub const fn is_empty(&self) -> bool {
        self.uploaded.is_empty()
            && self.downloaded.is_empty()
            && self.conflicts.is_empty()
            && self.skipped.is_empty()
            && self.merged.is_empty()
            && !self.header_changed
    }
}

/// How long a round may run; paths it has not reached by then wait for the next round.
pub const ROUND_LIMIT: Duration = Duration::from_secs(600);

/// Runs one sync round between the working copy in `local_root` and `remote`, for at most
/// [`ROUND_LIMIT`].
///
/// `state` is saved after every completed step, so an interrupted round resumes cleanly.
/// `vault.json` is checked before anything changes, and again before it is settled last.
/// A file that cannot be read or written on one side is left alone and named in
/// [`SyncReport::failed`]; the other files go on syncing.
///
/// # Errors
/// [`SyncError::Vanished`] before anything changed, when the remote lost its `vault.json`.
/// Other local I/O errors, sink errors and remote errors abort the round; the steps
/// completed before stay recorded.
pub fn sync_once(
    local_root: &Path,
    remote: &mut dyn Remote,
    state: &mut SyncState,
    sink: &mut dyn ConflictSink,
) -> Result<SyncReport, SyncError> {
    let now = Instant::now();
    let deadline = now.checked_add(ROUND_LIMIT).unwrap_or(now);
    sync_until(local_root, remote, state, sink, deadline)
}

/// [`sync_once`], with the paths not reached by `deadline` left for the next round.
///
/// # Errors
/// As [`sync_once`].
pub fn sync_until(
    local_root: &Path,
    remote: &mut dyn Remote,
    state: &mut SyncState,
    sink: &mut dyn ConflictSink,
    deadline: Instant,
) -> Result<SyncReport, SyncError> {
    let local = local::scan(local_root)?;
    let listed = objects::split(remote.list()?)?;
    let mut round = Round {
        root: local_root,
        remote,
        state,
        sink,
        report: SyncReport::default(),
        deadline,
    };
    for path in local.failed.iter().chain(&listed.failed) {
        objects::fail(&mut round, path);
    }
    let known = header::preflight(&mut round, listed.files.get(layout::HEADER))?;
    objects::objects(&mut round, &local.hashes, &listed.files)
        .and_then(|()| objects::shadows(&mut round, &listed.shadows))
        .and_then(|()| header::settle(&mut round, known.as_deref()))
        .map_err(midway)?;
    Ok(round.report)
}

/// Once files may have changed, a vanished remote is only out of reach.
fn midway(err: SyncError) -> SyncError {
    if matches!(err, SyncError::Vanished) {
        SyncError::Offline("the sync location disappeared".to_owned())
    } else {
        err
    }
}

/// What one round works with.
struct Round<'a> {
    root: &'a Path,
    remote: &'a mut dyn Remote,
    state: &'a mut SyncState,
    sink: &'a mut dyn ConflictSink,
    report: SyncReport,
    /// Paths not reached by then wait for the next round.
    deadline: Instant,
}

/// Picks the step for one path. A side that lacks the file always gets it back.
fn reconcile(
    round: &mut Round<'_>,
    path: &str,
    scanned: Option<&str>,
    remote: Option<&RemoteEntry>,
) -> Result<(), SyncError> {
    let base = round.state.base(path);
    let edited = scanned != base.map(|known| known.hash.as_str());
    let remote_changed =
        remote.map(|entry| entry.rev.as_str()) != base.map(|known| known.rev.as_str());
    match (scanned, remote) {
        (None, None) => round.state.clear_base(path),
        (None, Some(_)) => steps::download(round, path),
        (Some(hash), None) => steps::upload(round, path, hash),
        (Some(hash), Some(_)) if edited || remote_changed => {
            merge::merge(round, path, hash, edited)
        },
        (Some(_), Some(_)) => Ok(()),
    }
}

/// The local file's bytes if it still has the hash the scan saw.
fn ours(round: &Round<'_>, path: &str, scanned: &str) -> Result<Option<Vec<u8>>, SyncError> {
    let bytes = local::read(round.root, path)?;
    Ok(bytes.filter(|current| content_hash(current) == scanned))
}

/// True if the local file is still as the scan saw it (`None`: absent).
fn still(round: &Round<'_>, path: &str, scanned: Option<&str>) -> Result<bool, SyncError> {
    let hash = local::read(round.root, path)?.map(|current| content_hash(&current));
    Ok(hash.as_deref() == scanned)
}

/// What the remote holds at `path` right now, compared with our version.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum There {
    /// Exactly our bytes.
    Same,
    /// Something else.
    Other,
    /// Nothing.
    Nothing,
}

/// Downloads what the remote has at `path` and compares it. A listing or the base is never
/// enough to replace or delete a version: another device may have changed the file since.
fn there(round: &mut Round<'_>, path: &str) -> Result<There, SyncError> {
    let ours = local::read(round.root, path)?;
    match round.remote.get(path) {
        Ok((theirs, _)) if ours.as_ref() == Some(&theirs) => Ok(There::Same),
        Ok(_) => Ok(There::Other),
        Err(SyncError::NotFound(_)) => Ok(There::Nothing),
        Err(err) => Err(err),
    }
}

/// Leaves `path` for the next round.
fn skip(round: &mut Round<'_>, path: &str) {
    round.report.skipped.push(path.to_owned());
}
