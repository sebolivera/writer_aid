//! `vault.json`: checked before anything changes, settled last, never deleted.

use wa_vault::HeaderMerge;

use super::sink::Content;
use super::steps::{Fetched, agree, put};
use super::{Round, skip};
use crate::encode::content_hash;
use crate::error::SyncError;
use crate::layout::HEADER;
use crate::local;
use crate::remote::{Expect, RemoteEntry};

/// Checks the remote's header and answers its revision, before either side is changed.
///
/// Without a header the round stops, unless this is a deliberate first upload: then ours
/// goes first, so the place is claimed for this vault before any object arrives.
pub(super) fn preflight(
    round: &mut Round<'_>,
    listed: Option<&RemoteEntry>,
) -> Result<Option<String>, SyncError> {
    let Some(entry) = listed else {
        let first = round.state.base(HEADER).is_none() && round.sink.may_start_empty();
        return if first {
            claim(round)
        } else {
            Err(SyncError::Vanished)
        };
    };
    match checked(round)? {
        None => Err(SyncError::Vanished),
        Some((_, rev)) if rev != entry.rev => Err(SyncError::conflict(HEADER)),
        Some((_, rev)) => Ok(Some(rev)),
    }
}

/// Uploads our header to an empty place; answers its revision. A header that arrived
/// meanwhile stops the round, and the next one checks it.
fn claim(round: &mut Round<'_>) -> Result<Option<String>, SyncError> {
    let Some(ours) = local::read(round.root, HEADER)? else {
        return Ok(None);
    };
    round.sink.check(HEADER, &ours)?;
    let rev = round.remote.put(HEADER, &ours, &Expect::Absent)?;
    agree(round, HEADER, &ours, rev.clone())?;
    round.report.uploaded.push(HEADER.to_owned());
    Ok(Some(rev))
}

/// Fetches the exact bytes that may be installed, and checks them.
fn checked(round: &mut Round<'_>) -> Result<Fetched, SyncError> {
    match round.remote.get(HEADER) {
        Ok((theirs, rev)) => {
            round.sink.check(HEADER, &theirs)?;
            Ok(Some((theirs, rev)))
        },
        Err(SyncError::NotFound(_)) => Ok(None),
        Err(err) => Err(err),
    }
}

/// Settles the header after the objects. If anything moved, the remote's header is
/// fetched and checked again, so a location swapped during the round is noticed.
pub(super) fn settle(round: &mut Round<'_>, known: Option<&str>) -> Result<(), SyncError> {
    let hash = local::read(round.root, HEADER)?.map(|bytes| content_hash(&bytes));
    let base = round.state.base(HEADER);
    let agreed = known.is_some()
        && base.map(|base| base.rev.as_str()) == known
        && base.map(|base| &base.hash) == hash.as_ref();
    if agreed && round.report.is_empty() {
        return Ok(());
    }
    let theirs = checked(round)?;
    let ours = local::read(round.root, HEADER)?;
    match (ours, theirs) {
        (_, None) if known.is_some() => Err(SyncError::conflict(HEADER)),
        (None, None) => Ok(()),
        (Some(ours), None) => {
            round.sink.check(HEADER, &ours)?;
            send(round, &ours, &Expect::Absent)
        },
        (None, Some((theirs, rev))) => install(round, &theirs, rev),
        (Some(ours), Some((theirs, rev))) => both(round, &ours, &theirs, rev),
    }
}

fn send(round: &mut Round<'_>, bytes: &[u8], expect: &Expect) -> Result<(), SyncError> {
    if !put(round, HEADER, bytes, expect)? {
        skip(round, HEADER);
    }
    Ok(())
}

/// Both sides have a header: a one-sided change travels, two changes are combined. A
/// format 3 header that would bring back a retired passphrase is never installed: the
/// join goes back instead (the rollback guard, ADR 0020); ours is joined before it leaves.
fn both(round: &mut Round<'_>, ours: &[u8], theirs: &[u8], rev: String) -> Result<(), SyncError> {
    let base = round.state.base(HEADER);
    let same_rev = base.is_some_and(|base| base.rev == rev);
    let edited = base.is_none_or(|base| base.hash != content_hash(ours));
    if ours == theirs {
        return if same_rev && !edited {
            Ok(())
        } else {
            agree(round, HEADER, theirs, rev)
        };
    }
    if round.sink.inspect(HEADER, ours) == Content::Unreadable {
        return install(round, theirs, rev);
    }
    if !edited && !same_rev {
        return match round.sink.rolled_back(ours, theirs) {
            Ok(Some(joined)) => {
                write(round, &joined)?;
                send(round, &joined, &Expect::Rev(rev))
            },
            Ok(None) => install(round, theirs, rev),
            Err(SyncError::Conflict(_)) => {
                skip(round, HEADER);
                Ok(())
            },
            Err(err) => Err(err),
        };
    }
    let format_3 = wa_vault::Header::parse(ours).is_ok_and(|h| h.format() == wa_vault::Format::V3);
    if edited && same_rev && !format_3 {
        return send(round, ours, &Expect::Rev(rev));
    }
    let merged = match round.sink.merge_header(ours, theirs) {
        Err(SyncError::Conflict(_)) => {
            skip(round, HEADER);
            return Ok(());
        },
        merged => merged?,
    };
    match merged {
        HeaderMerge::Ours => send(round, ours, &Expect::Rev(rev)),
        HeaderMerge::Theirs => install(round, theirs, rev),
        HeaderMerge::Both(merged) => {
            write(round, &merged)?;
            send(round, &merged, &Expect::Rev(rev))
        },
    }
}

fn install(round: &mut Round<'_>, theirs: &[u8], rev: String) -> Result<(), SyncError> {
    write(round, theirs)?;
    agree(round, HEADER, theirs, rev)?;
    round.report.downloaded.push(HEADER.to_owned());
    Ok(())
}

fn write(round: &mut Round<'_>, bytes: &[u8]) -> Result<(), SyncError> {
    local::write(round.root, HEADER, bytes)?;
    round.report.header_changed = true;
    Ok(())
}
