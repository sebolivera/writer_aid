//! Steps for a path that changed on one side only.

use super::{Round, ours, skip, still};
use crate::encode::content_hash;
use crate::error::SyncError;
use crate::local;
use crate::remote::{Expect, RemoteEntry};
use crate::state::Base;

/// Only the local side changed: upload the file, or delete the remote copy.
pub(super) fn push(
    round: &mut Round<'_>,
    path: &str,
    scanned: Option<&str>,
    remote: Option<&RemoteEntry>,
) -> Result<(), SyncError> {
    match (scanned, remote) {
        (Some(hash), Some(entry)) => upload(round, path, hash, &Expect::Rev(entry.rev.clone())),
        (Some(hash), None) => upload(round, path, hash, &Expect::Absent),
        (None, Some(entry)) => delete_remote(round, path, &entry.rev),
        (None, None) => round.state.clear_base(path),
    }
}

/// Uploads the local file if it still matches the scan.
pub(super) fn upload(
    round: &mut Round<'_>,
    path: &str,
    scanned: &str,
    expect: &Expect,
) -> Result<(), SyncError> {
    let Some(bytes) = ours(round, path, scanned)? else {
        skip(round, path);
        return Ok(());
    };
    send(round, path, &bytes, expect)
}

/// Puts `bytes` and records the new base; a remote conflict leaves the path for later.
pub(super) fn send(
    round: &mut Round<'_>,
    path: &str,
    bytes: &[u8],
    expect: &Expect,
) -> Result<(), SyncError> {
    match round.remote.put(path, bytes, expect) {
        Ok(rev) => {
            round.state.set_base(
                path,
                Base {
                    hash: content_hash(bytes),
                    rev,
                },
            )?;
            round.report.uploaded.push(path.to_owned());
            Ok(())
        },
        Err(SyncError::Conflict(_) | SyncError::NotFound(_)) => {
            skip(round, path);
            Ok(())
        },
        Err(err) => Err(err),
    }
}

fn delete_remote(round: &mut Round<'_>, path: &str, rev: &str) -> Result<(), SyncError> {
    if !still(round, path, None)? {
        skip(round, path);
        return Ok(());
    }
    match round.remote.delete(path, rev) {
        Ok(()) | Err(SyncError::NotFound(_)) => {
            round.state.clear_base(path)?;
            round.report.deleted_remote.push(path.to_owned());
            Ok(())
        },
        Err(SyncError::Conflict(_)) => {
            skip(round, path);
            Ok(())
        },
        Err(err) => Err(err),
    }
}

/// Only the remote side changed: download the file, or delete the local copy.
pub(super) fn pull(
    round: &mut Round<'_>,
    path: &str,
    scanned: Option<&str>,
    on_remote: bool,
) -> Result<(), SyncError> {
    if on_remote {
        download(round, path, scanned)
    } else {
        delete_local(round, path, scanned)
    }
}

/// Downloads the remote file over a local file that still matches the scan.
pub(super) fn download(
    round: &mut Round<'_>,
    path: &str,
    scanned: Option<&str>,
) -> Result<(), SyncError> {
    let Some((theirs, rev)) = fetch(round, path)? else {
        return Ok(());
    };
    if !still(round, path, scanned)? {
        skip(round, path);
        return Ok(());
    }
    local::write(round.root, path, &theirs)?;
    round.state.set_base(
        path,
        Base {
            hash: content_hash(&theirs),
            rev,
        },
    )?;
    round.report.downloaded.push(path.to_owned());
    Ok(())
}

/// A downloaded file and its revision, or `None` when it vanished since the listing.
pub(super) type Fetched = Option<(Vec<u8>, String)>;

/// Gets a remote file; a file that vanished since the listing is skipped.
pub(super) fn fetch(round: &mut Round<'_>, path: &str) -> Result<Fetched, SyncError> {
    match round.remote.get(path) {
        Ok(found) => Ok(Some(found)),
        Err(SyncError::NotFound(_)) => {
            skip(round, path);
            Ok(None)
        },
        Err(err) => Err(err),
    }
}

fn delete_local(round: &mut Round<'_>, path: &str, scanned: Option<&str>) -> Result<(), SyncError> {
    if !still(round, path, scanned)? {
        skip(round, path);
        return Ok(());
    }
    local::remove(round.root, path)?;
    round.state.clear_base(path)?;
    round.report.deleted_local.push(path.to_owned());
    Ok(())
}
