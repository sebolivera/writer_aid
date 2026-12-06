//! Conflict files left by sync tools: the only remote files the engine ever deletes.

use super::merge::{Kept, decide, keep};
use super::plan::Plan;
use super::sink::{Content, Standing};
use super::steps::replace;
use super::{Round, There, skip, still, there};
use crate::encode::content_hash;
use crate::error::SyncError;
use crate::layout;
use crate::local;
use crate::remote::RemoteEntry;

/// Takes in a conflict file of `original`, and deletes it only once everything in it is
/// on the remote elsewhere. Every round looks at it afresh, so it can be stopped anywhere.
///
/// Conflict files of the header, and files that fail the check, are left alone.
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
    let checked = round.sink.check(original, &theirs).is_ok();
    if !checked || !is_elsewhere(round, original, &theirs)? {
        skip(round, &entry.path);
        return Ok(());
    }
    match round.remote.delete(&entry.path, &rev) {
        Ok(()) | Err(SyncError::NotFound(_)) => Ok(()),
        Err(SyncError::Conflict(_)) => {
            skip(round, &entry.path);
            Ok(())
        },
        Err(err) => Err(err),
    }
}

/// Whether the remote holds all of `theirs` elsewhere; if not, works towards it.
fn is_elsewhere(round: &mut Round<'_>, original: &str, theirs: &[u8]) -> Result<bool, SyncError> {
    let found = round.sink.inspect(original, theirs);
    let Some(mine) = local::read(round.root, original)? else {
        return match found {
            Content::Sealed => Ok(false),
            Content::Live | Content::Gone => replace(round, original, theirs).map(|()| false),
            Content::Unreadable => Ok(keep(round, original, theirs, &[])? == Kept::There),
        };
    };
    if mine == theirs {
        return Ok(there(round, original)? == There::Same);
    }
    match decide(round, original, &mine, theirs, Standing::Edited) {
        Plan::Wait | Plan::Damaged => Ok(false),
        Plan::Ours => Ok(there(round, original)? == There::Same),
        Plan::Theirs => replace(round, original, theirs).map(|()| false),
        Plan::KeepTheirs => Ok(keep(round, original, theirs, &mine)? == Kept::There),
        Plan::KeepOurs => {
            let kept = keep(round, original, &mine, theirs)? != Kept::Not;
            if kept && still(round, original, Some(&content_hash(&mine)))? {
                replace(round, original, theirs)?;
            }
            Ok(false)
        },
    }
}
