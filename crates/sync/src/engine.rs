//! One sync round: compare each path's local hash, remote revision and recorded base.

mod merge;
mod steps;

#[cfg(test)]
mod fault_tests;
#[cfg(test)]
mod model;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::encode::content_hash;
use crate::error::SyncError;
use crate::layout;
use crate::local;
use crate::remote::{Remote, RemoteEntry};
use crate::state::SyncState;

/// Receives the remote version of a file before the local version replaces it.
pub trait ConflictSink {
    /// Keeps `theirs`, the remote content of `path`, for example as a conflict-copy page.
    ///
    /// Return only once `theirs` is stored for good: the remote copy is overwritten next.
    /// Never called for `vault.json`.
    ///
    /// # Errors
    /// Any error aborts the round before the remote copy is touched.
    fn on_conflict(&mut self, path: &str, theirs: &[u8]) -> Result<(), SyncError>;
}

/// What one round changed. Every entry is a vault-relative path.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SyncReport {
    /// Uploaded to the remote.
    pub uploaded: Vec<String>,
    /// Downloaded into the working copy.
    pub downloaded: Vec<String>,
    /// Deleted from the working copy because the remote deleted them.
    pub deleted_local: Vec<String>,
    /// Deleted from the remote because the working copy deleted them.
    pub deleted_remote: Vec<String>,
    /// Remote versions handed to the [`ConflictSink`].
    pub conflicts: Vec<String>,
    /// Left for the next round because a side changed while this one ran.
    pub skipped: Vec<String>,
    /// Both sides changed `vault.json` and the remote version replaced the local one.
    pub header_overwritten: bool,
}

impl SyncReport {
    /// True when the round changed nothing and left nothing for later.
    pub const fn is_empty(&self) -> bool {
        self.uploaded.is_empty()
            && self.downloaded.is_empty()
            && self.deleted_local.is_empty()
            && self.deleted_remote.is_empty()
            && self.conflicts.is_empty()
            && self.skipped.is_empty()
            && !self.header_overwritten
    }
}

/// Runs one sync round between the working copy in `local_root` and `remote`.
///
/// `state` is saved after every completed step, so an interrupted round resumes cleanly.
///
/// # Errors
/// Local I/O errors, sink errors and remote errors other than a per-file conflict abort
/// the round; the steps completed before stay recorded.
pub fn sync_once(
    local_root: &Path,
    remote: &mut dyn Remote,
    state: &mut SyncState,
    sink: &mut dyn ConflictSink,
) -> Result<SyncReport, SyncError> {
    let local = local::scan(local_root)?;
    let (remote_files, shadows) = split(remote.list()?);
    let mut paths: BTreeSet<String> = local.keys().chain(remote_files.keys()).cloned().collect();
    paths.extend(
        state
            .paths()
            .filter(|path| layout::is_synced(path))
            .map(str::to_owned),
    );
    let mut round = Round {
        root: local_root,
        remote,
        state,
        sink,
        report: SyncReport::default(),
    };
    for path in &paths {
        let scanned = local.get(path).map(String::as_str);
        reconcile(&mut round, path, scanned, remote_files.get(path))?;
    }
    for (original, entry) in &shadows {
        merge::absorb(&mut round, original, entry)?;
    }
    Ok(round.report)
}

/// Synced files by path, and conflict files with the path each one shadows.
type Listing = (BTreeMap<String, RemoteEntry>, Vec<(String, RemoteEntry)>);

fn split(entries: Vec<RemoteEntry>) -> Listing {
    let mut files = BTreeMap::new();
    let mut shadows = Vec::new();
    for entry in entries {
        if layout::is_synced(&entry.path) {
            files.insert(entry.path.clone(), entry);
        } else if let Some(original) = layout::shadowed(&entry.path) {
            shadows.push((original, entry));
        }
    }
    (files, shadows)
}

/// What one round works with.
struct Round<'a> {
    root: &'a Path,
    remote: &'a mut dyn Remote,
    state: &'a mut SyncState,
    sink: &'a mut dyn ConflictSink,
    report: SyncReport,
}

/// Picks the step for one path from which sides changed since the base.
fn reconcile(
    round: &mut Round<'_>,
    path: &str,
    scanned: Option<&str>,
    remote: Option<&RemoteEntry>,
) -> Result<(), SyncError> {
    let base = round.state.base(path);
    let local_changed = scanned != base.map(|known| known.hash.as_str());
    let remote_changed =
        remote.map(|entry| entry.rev.as_str()) != base.map(|known| known.rev.as_str());
    match (local_changed, remote_changed) {
        (false, false) => Ok(()),
        (true, false) => steps::push(round, path, scanned, remote),
        (false, true) => steps::pull(round, path, scanned, remote.is_some()),
        (true, true) => merge::merge(round, path, scanned, remote.is_some()),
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

/// Leaves `path` for the next round.
fn skip(round: &mut Round<'_>, path: &str) {
    round.report.skipped.push(path.to_owned());
}
