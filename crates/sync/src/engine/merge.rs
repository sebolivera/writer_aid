//! Objects both sides hold.

use super::objects::{fail, only_this};
use super::plan::{Plan, plan};
use super::sink::{Content, Standing};
use super::steps::{agree, fetch, install, send};
use super::{Round, There, ours, skip, still, there};
use crate::error::SyncError;
use crate::lineage::Relation;

/// Both sides have the path, and a side changed: fetch theirs and follow the [`plan`].
///
/// This is also how a local change is uploaded: that nothing changed on the remote does not
/// prove that ours is built on it. A restored backup, for example, is not.
pub(super) fn merge(
    round: &mut Round<'_>,
    path: &str,
    scanned: &str,
    edited: bool,
) -> Result<(), SyncError> {
    let Some((theirs, rev)) = fetch(round, path)? else {
        return Ok(());
    };
    let Some(mine) = ours(round, path, scanned)? else {
        skip(round, path);
        return Ok(());
    };
    if mine == theirs {
        return agree(round, path, &theirs, rev);
    }
    match decide(round, path, &mine, &theirs, standing(round, path, edited)) {
        Plan::Wait => skip(round, path),
        Plan::Damaged => fail(round, path),
        Plan::Theirs => install(round, path, &theirs, rev)?,
        Plan::Ours => send(round, path, &mine, rev)?,
        Plan::KeepOurs => {
            if keep(round, path, &mine, &theirs)? == Kept::Not {
                return Ok(());
            }
            if still(round, path, Some(scanned))? {
                install(round, path, &theirs, rev)?;
            } else {
                skip(round, path);
            }
        },
        Plan::KeepTheirs => match keep(round, path, &theirs, &mine)? {
            Kept::There => send(round, path, &mine, rev)?,
            Kept::Here => skip(round, path),
            Kept::Not => {},
        },
    }
    Ok(())
}

fn standing(round: &Round<'_>, path: &str, edited: bool) -> Standing {
    if round.sink.only_downloads() {
        Standing::Downloaded
    } else if round.sink.is_borrowed(path) {
        Standing::Borrowed
    } else if edited {
        Standing::Edited
    } else {
        Standing::Untouched
    }
}

/// The plan for two differing versions of `path`.
pub(super) fn decide(
    round: &Round<'_>,
    path: &str,
    mine: &[u8],
    theirs: &[u8],
    standing: Standing,
) -> Plan {
    let held = round.sink.inspect(path, mine);
    let found = round.sink.inspect(path, theirs);
    let readable = |content| matches!(content, Content::Live | Content::Gone);
    let relation = if readable(held) && readable(found) {
        round.sink.relation(path, mine, theirs)
    } else {
        Relation::Unproven
    };
    plan(held, found, relation, standing)
}

/// How safe a version is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kept {
    /// It waits: it could not be kept yet, or its copy differs on the remote, where it may
    /// have been edited or purged. The next round settles the copy, then keeps it again.
    Not,
    /// Stored on this device; the next round uploads the copy.
    Here,
    /// On the remote too, or it needs no copy there.
    There,
}

/// Keeps a version of `path`, replaced by `instead`, and says how safe it is now. A copy
/// that cannot be read on one side is named as failed, and `path` waits.
///
/// Looking at the remote lets the writer in, so the copy is kept again afterwards. For the
/// same reason the caller has to check that our file is [`still`] there before replacing it.
pub(super) fn keep(
    round: &mut Round<'_>,
    path: &str,
    version: &[u8],
    instead: &[u8],
) -> Result<Kept, SyncError> {
    match round.sink.keep(path, version, instead) {
        Ok(None) => Ok(Kept::There),
        Ok(Some(copy)) => {
            let found = match there(round, &copy) {
                Err(err) if only_this(&err, &copy) => {
                    fail(round, &copy);
                    skip(round, path);
                    return Ok(Kept::Not);
                },
                found => found?,
            };
            let again = round.sink.keep(path, version, instead);
            let unchanged = again.is_ok_and(|again| again == Some(copy));
            let state = match found {
                There::Same if unchanged => return Ok(Kept::There),
                There::Nothing if unchanged => Kept::Here,
                There::Same | There::Nothing | There::Other => {
                    skip(round, path);
                    Kept::Not
                },
            };
            round.report.conflicts.push(path.to_owned());
            Ok(state)
        },
        Err(SyncError::Conflict(_)) => {
            skip(round, path);
            Ok(Kept::Not)
        },
        Err(err) => Err(err),
    }
}
