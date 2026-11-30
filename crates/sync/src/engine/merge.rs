//! Steps for a path both sides changed, and for sync-tool conflict files.

use super::steps::{download, fetch, send, upload};
use super::{Round, ours, skip, still};
use crate::encode::content_hash;
use crate::error::SyncError;
use crate::layout;
use crate::local;
use crate::remote::{Expect, RemoteEntry};
use crate::state::Base;

/// Both sides changed since the base.
///
/// A local delete loses to a remote edit, a local edit survives a remote delete, and two
/// edits keep both versions: theirs goes to the sink, ours replaces it on the remote.
pub(super) fn merge(
    round: &mut Round<'_>,
    path: &str,
    scanned: Option<&str>,
    on_remote: bool,
) -> Result<(), SyncError> {
    match (scanned, on_remote) {
        (None, false) => round.state.clear_base(path),
        (None, true) => download(round, path, None),
        (Some(hash), false) => upload(round, path, hash, &Expect::Absent),
        (Some(hash), true) => both_edited(round, path, hash),
    }
}

fn both_edited(round: &mut Round<'_>, path: &str, scanned: &str) -> Result<(), SyncError> {
    let Some((theirs, rev)) = fetch(round, path)? else {
        return Ok(());
    };
    let theirs_hash = content_hash(&theirs);
    if theirs_hash == scanned {
        return round.state.set_base(
            path,
            Base {
                hash: theirs_hash,
                rev,
            },
        );
    }
    if path == layout::HEADER {
        return overwrite_header(round, scanned, &theirs, rev);
    }
    let Some(mine) = ours(round, path, scanned)? else {
        skip(round, path);
        return Ok(());
    };
    if round.state.handed(path) != Some(rev.as_str()) {
        round.sink.on_conflict(path, &theirs)?;
        round.state.set_handed(path, &rev)?;
        round.report.conflicts.push(path.to_owned());
    }
    send(round, path, &mine, &Expect::Rev(rev))
}

/// Both sides changed the header: the remote version wins.
fn overwrite_header(
    round: &mut Round<'_>,
    scanned: &str,
    theirs: &[u8],
    rev: String,
) -> Result<(), SyncError> {
    let path = layout::HEADER;
    if !still(round, path, Some(scanned))? {
        skip(round, path);
        return Ok(());
    }
    local::write(round.root, path, theirs)?;
    round.state.set_base(
        path,
        Base {
            hash: content_hash(theirs),
            rev,
        },
    )?;
    round.report.downloaded.push(path.to_owned());
    round.report.header_overwritten = true;
    Ok(())
}

/// Hands a sync-tool conflict file to the sink as theirs for `original`, then deletes it.
///
/// Conflict files of the header are left alone, and so are copies identical to ours.
pub(super) fn absorb(
    round: &mut Round<'_>,
    original: &str,
    entry: &RemoteEntry,
) -> Result<(), SyncError> {
    if original == layout::HEADER {
        return Ok(());
    }
    let (theirs, rev) = match round.remote.get(&entry.path) {
        Ok(found) => found,
        Err(SyncError::NotFound(_)) => return Ok(()),
        Err(err) => return Err(err),
    };
    let duplicate = local::read(round.root, original)?.is_some_and(|mine| mine == theirs);
    if !duplicate && round.state.handed(&entry.path) != Some(rev.as_str()) {
        round.sink.on_conflict(original, &theirs)?;
        round.state.set_handed(&entry.path, &rev)?;
        round.report.conflicts.push(original.to_owned());
    }
    match round.remote.delete(&entry.path, &rev) {
        Ok(()) | Err(SyncError::NotFound(_)) => round.state.clear_handed(&entry.path),
        Err(SyncError::Conflict(_)) => {
            skip(round, &entry.path);
            Ok(())
        },
        Err(err) => Err(err),
    }
}
