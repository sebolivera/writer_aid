//! Keeping versions that lost: as conflict-copy pages or relationships, or encrypted in
//! `local/conflicts/`.
//!
//! A copy's id comes from what the version says, so every device uses the same copy and
//! keeping a version again adds nothing. Only a copy that still says exactly the same
//! counts, checked on disk every time.

use serde::Serialize;
use serde::de::DeserializeOwned;
use wa_domain::{
    DeviceState, Id, KindKey, MarkRecord, Page, PageId, PageMeta, PageRecord, Rank, RelationRecord,
    SnapshotRecord, Timestamp, builtin,
};
use wa_sync::lineage::Lineage;
use wa_sync::{SyncError, content_hash};
use wa_vault::{ObjectKind, Vault, fsx};
use wa_workspace::is_copy_of;

use super::{keep_mark, peek};
use crate::error::AppError;
use crate::load::{self, Object, Read};
use crate::paths::Paths;
use crate::session::Unlocked;

/// What a decrypted version of an object says.
pub(super) enum Version {
    /// A page or tombstone.
    Page(PageRecord),
    /// A snapshot, or its marker.
    Snapshot(SnapshotRecord),
    /// A device's state.
    Device(Box<DeviceState>),
    /// A reading mark, or its marker.
    Mark(MarkRecord),
    /// A relationship, or its marker.
    Relation(RelationRecord),
    /// Authentic, but not understood by this version of the app.
    Unknown,
    /// Altered, truncated or from elsewhere.
    Damaged,
}

/// Decrypts `sealed`, a version of `object`. The lineage is there unless it is unusable.
pub(super) fn read(vault: &Vault, object: Object, sealed: &[u8]) -> (Version, Option<Lineage>) {
    let Ok(Some(plain)) = peek::open_theirs(vault, object, sealed) else {
        return (Version::Damaged, None);
    };
    let parsed = match object.kind {
        ObjectKind::Page => parse(&plain, Version::Page),
        ObjectKind::Snapshot => parse(&plain, Version::Snapshot),
        ObjectKind::Device => parse(&plain, Version::Device),
        ObjectKind::Mark => parse(&plain, Version::Mark),
        ObjectKind::Relation => parse(&plain, Version::Relation),
        ObjectKind::Secret => None,
    };
    parsed.map_or((Version::Unknown, None), |(version, lineage)| {
        (version, Some(lineage))
    })
}

fn parse<T: DeserializeOwned + Serialize>(
    plain: &[u8],
    as_version: impl FnOnce(T) -> Version,
) -> Option<(Version, Lineage)> {
    load::parse(plain).map(|(record, lineage)| (as_version(record), lineage))
}

/// Makes sure `sealed` is kept because `instead` takes its place. Answers the copy, and
/// whether it is new; `None` if there is nothing to copy or it was set aside.
pub(super) fn keep(
    open: &mut Unlocked,
    paths: &Paths,
    (object, sealed, instead): (Object, &[u8], &[u8]),
    now: Timestamp,
) -> Result<Option<(Object, bool)>, AppError> {
    let (version, lineage) = read(open.vault(), object, sealed);
    let (Some(lineage), false) = (lineage, matches!(version, Version::Unknown)) else {
        stash(paths, object, sealed)?;
        return Ok(None);
    };
    if let Version::Mark(record) = version {
        let MarkRecord::Live(mark) = record else {
            return Ok(None);
        };
        return keep_mark::keep(open, (object, &lineage), &mark).map(Some);
    }
    if let Version::Relation(record) = version {
        return relation::keep(open, (object, &lineage), record, now);
    }
    let (replacement, _lineage) = read(open.vault(), object, instead);
    let Some(page) = writing(object, version, &replacement, now)? else {
        return Ok(None);
    };
    let (id, new) = copy(open, (object, &lineage), &page, now)?;
    Ok(Some((copy_object(id), new)))
}

/// The writing in `version` as a page; `None` if it holds none that `instead` lacks.
fn writing(
    object: Object,
    version: Version,
    instead: &Version,
    now: Timestamp,
) -> Result<Option<Page>, AppError> {
    Ok(match version {
        Version::Page(PageRecord::Live(page)) => Some(*page),
        Version::Snapshot(SnapshotRecord::Live(snapshot)) => Some(Page {
            id: snapshot.page,
            meta: snapshot.meta,
            body: snapshot.body,
            extra: snapshot.extra,
        }),
        Version::Device(state) => {
            let other = match instead {
                Version::Device(other) => other.bridge.as_ref().map(|note| &note.text),
                Version::Page(_)
                | Version::Snapshot(_)
                | Version::Mark(_)
                | Version::Relation(_)
                | Version::Unknown
                | Version::Damaged => None,
            };
            let note = state.bridge.map(|note| note.text);
            let note = note.filter(|text| !text.trim().is_empty() && Some(text) != other);
            note.map(|text| note_page(object, text, now)).transpose()?
        },
        Version::Page(PageRecord::Gone(_))
        | Version::Snapshot(SnapshotRecord::Gone(_))
        | Version::Mark(_)
        | Version::Relation(_)
        | Version::Unknown
        | Version::Damaged => None,
    })
}

/// A note with the "what happens next?" text of a device's state. Its word counts and last
/// position are not writing and are not kept.
fn note_page(object: Object, body: String, now: Timestamp) -> Result<Page, AppError> {
    let meta = PageMeta {
        kind: KindKey::new(builtin::NOTE).map_err(|_err| AppError::Malformed)?,
        title: "What happens next?".to_owned(),
        parent: None,
        rank: Rank::initial(),
        status: None,
        synopsis: String::new(),
        tags: Vec::new(),
        aliases: Vec::new(),
        fields: std::collections::BTreeMap::new(),
        template: None,
        created: now,
        updated: now,
        trashed: None,
        story_date: None,
        calendar: None,
        extra: std::collections::BTreeMap::new(),
    };
    Ok(Page {
        id: Id::from_bytes(object.id),
        meta,
        body,
        extra: wa_domain::Extra::new(),
    })
}

/// Makes sure a copy on disk holds exactly `page`, the writing of a version of `object`.
/// Answers the copy, and whether it is new.
///
/// A copy that was edited (by any version of the app) or purged protects nothing any more: the next id is tried.
///
/// # Errors
/// [`SyncError::Conflict`] if a copy was made but its file is gone or unreadable: the
/// version must not be replaced until sync has brought the copy back.
fn copy(
    open: &mut Unlocked,
    (object, lineage): (Object, &Lineage),
    page: &Page,
    now: Timestamp,
) -> Result<(PageId, bool), AppError> {
    let missing = || SyncError::Conflict("a conflict copy is missing".to_owned());
    for attempt in 0..=u32::MAX {
        let id = object
            .copy_id(lineage, attempt)
            .ok_or(AppError::Malformed)?;
        match load::read::<PageRecord>(open.vault(), copy_object(id)) {
            Read::Found((PageRecord::Live(held), _)) if is_copy_of(&held, page) => {
                return Ok((id, false));
            },
            Read::Found(_) | Read::Newer => {},
            Read::Absent => {
                if !open.workspace.add_conflict_copy(id, page.clone(), now)? {
                    return Err(missing().into());
                }
                open.conflicts.insert(id);
                log::info!("sync kept a version as a conflict copy");
                return Ok((id, true));
            },
            Read::Unreadable => return Err(missing().into()),
        }
    }
    Err(missing().into())
}

/// The object of the conflict copy `id`.
const fn copy_object(id: PageId) -> Object {
    Object {
        kind: ObjectKind::Page,
        id: *id.as_bytes(),
    }
}

/// Keeps an encrypted version in `local/conflicts/` until it can be imported.
pub(super) fn stash(paths: &Paths, object: Object, sealed: &[u8]) -> Result<(), AppError> {
    let (folder, _name) = object.parts();
    let id = Id::<()>::from_bytes(object.id);
    let name = format!("{folder}-{id}-{}.wa", content_hash(sealed));
    fsx::write_atomic(&paths.kept().join(name), sealed)?;
    log::warn!("sync kept an encrypted version in local/conflicts");
    Ok(())
}

mod relation;
#[cfg(test)]
mod tests;
