//! Transfers of one object: fetch, download, upload, install.

use super::{Round, ours, skip, still};
use crate::encode::content_hash;
use crate::error::SyncError;
use crate::local;
use crate::remote::Expect;
use crate::state::Base;

/// Uploads a file the remote does not have, if it still matches the scan.
pub(super) fn upload(round: &mut Round<'_>, path: &str, scanned: &str) -> Result<(), SyncError> {
    let sent = match ours(round, path, scanned)? {
        Some(bytes) => put(round, path, &bytes, &Expect::Absent)?,
        None => false,
    };
    if !sent {
        skip(round, path);
    }
    Ok(())
}

/// Replaces the remote file at `rev`, which ours is built on or which is kept there.
pub(super) fn send(
    round: &mut Round<'_>,
    path: &str,
    bytes: &[u8],
    rev: String,
) -> Result<(), SyncError> {
    if !put(round, path, bytes, &Expect::Rev(rev))? {
        skip(round, path);
    }
    Ok(())
}

/// Puts `bytes` and records the new base; false on a remote conflict.
pub(super) fn put(
    round: &mut Round<'_>,
    path: &str,
    bytes: &[u8],
    expect: &Expect,
) -> Result<bool, SyncError> {
    match round.remote.put(path, bytes, expect) {
        Ok(rev) => {
            agree(round, path, bytes, rev)?;
            round.report.uploaded.push(path.to_owned());
            Ok(true)
        },
        Err(SyncError::Conflict(_) | SyncError::NotFound(_)) => Ok(false),
        Err(err) => Err(err),
    }
}

/// Makes `bytes` ours without agreeing with the remote; a later round uploads them.
pub(super) fn replace(round: &mut Round<'_>, path: &str, bytes: &[u8]) -> Result<(), SyncError> {
    local::write(round.root, path, bytes)?;
    round.sink.installed(path);
    round.report.merged.push(path.to_owned());
    Ok(())
}

/// Downloads a file this device does not have.
pub(super) fn download(round: &mut Round<'_>, path: &str) -> Result<(), SyncError> {
    let Some((theirs, rev)) = fetch(round, path)? else {
        return Ok(());
    };
    if !still(round, path, None)? {
        skip(round, path);
        return Ok(());
    }
    install(round, path, &theirs, rev)
}

/// Writes checked remote bytes into the working copy and records them as the base.
pub(super) fn install(
    round: &mut Round<'_>,
    path: &str,
    theirs: &[u8],
    rev: String,
) -> Result<(), SyncError> {
    local::write(round.root, path, theirs)?;
    round.sink.installed(path);
    agree(round, path, theirs, rev)?;
    round.report.downloaded.push(path.to_owned());
    Ok(())
}

/// Records that both sides hold `bytes`, at `rev` on the remote.
pub(super) fn agree(
    round: &mut Round<'_>,
    path: &str,
    bytes: &[u8],
    rev: String,
) -> Result<(), SyncError> {
    let hash = content_hash(bytes);
    round.state.set_base(path, Base { hash, rev })
}

/// A downloaded file and its revision, or `None` when it was left for later.
pub(super) type Fetched = Option<(Vec<u8>, String)>;

/// Gets and checks a remote file; one that vanished or may not be used is skipped.
pub(super) fn fetch(round: &mut Round<'_>, path: &str) -> Result<Fetched, SyncError> {
    let checked = round.remote.get(path).and_then(|(theirs, rev)| {
        round.sink.check(path, &theirs)?;
        Ok((theirs, rev))
    });
    match checked {
        Ok(found) => Ok(Some(found)),
        Err(SyncError::NotFound(_) | SyncError::Conflict(_)) => {
            skip(round, path);
            Ok(None)
        },
        Err(err) => Err(err),
    }
}
