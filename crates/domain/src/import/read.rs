//! One page or snapshot file back into the record it was exported from.

use super::front::{Front, Why};
use crate::export::{CALENDAR, DATA_KEY, PageData, SNAPSHOT_OF_KEY, STORY_DATE, SnapshotData};
use crate::ids::{PageId, SnapshotId};
use crate::page::Extra;
use crate::page::{Page, PageMeta, Status};
use crate::rank::Rank;
use crate::slug::KindKey;
use crate::snapshot::Snapshot;
use crate::time::Timestamp;

/// The page a page file describes, with the ids it had; `body` still holds `[[name]]` links.
pub(super) fn page(front: &Front, body: &str, now: Timestamp) -> Result<Page, Why> {
    let id = front.text("id")?.ok_or("no Writer Aid id")?;
    let id = PageId::parse(&id).map_err(|_err| "the id is not valid")?;
    let kind = front.text("kind")?.ok_or("no kind")?;
    let kind = KindKey::new(&kind).map_err(|_err| "the kind is not valid")?;
    let title = front.text("title")?.ok_or("no title")?;
    let mut data: PageData = front.json(DATA_KEY)?.unwrap_or_default();
    let story_date =
        take(&mut data.meta, STORY_DATE).map_err(|()| "the story date is not valid")?;
    let calendar = take(&mut data.meta, CALENDAR).map_err(|()| "the calendar is not valid")?;
    let created = front.time("created")?.unwrap_or(now);
    let meta = PageMeta {
        kind,
        title,
        parent: parent(front)?,
        rank: rank(front)?,
        status: front.json::<Status>("status")?,
        synopsis: front.text("synopsis")?.unwrap_or_default(),
        tags: front.texts("tags")?,
        aliases: front.texts("aliases")?,
        fields: data.fields,
        template: data.template,
        created,
        updated: front.time("updated")?.unwrap_or(created),
        trashed: None,
        story_date,
        calendar,
        extra: data.meta,
    };
    Ok(Page {
        id,
        meta,
        body: body.to_owned(),
        extra: data.page,
    })
}

/// The snapshot a snapshot file describes; `page` is the id its page had.
pub(super) fn snapshot(front: &Front, body: &str, now: Timestamp) -> Result<Snapshot, Why> {
    let page = front
        .text(SNAPSHOT_OF_KEY)?
        .ok_or("no page for the snapshot")?;
    let page = PageId::parse(&page).map_err(|_err| "the snapshot's page id is not valid")?;
    let id = front.text("id")?.ok_or("no Writer Aid id")?;
    let id = SnapshotId::parse(&id).map_err(|_err| "the id is not valid")?;
    let data: SnapshotData = front.json(DATA_KEY)?.ok_or("no snapshot metadata")?;
    Ok(Snapshot {
        id,
        page,
        label: front.text("label")?.unwrap_or_default(),
        taken: front.time("taken")?.unwrap_or(now),
        meta: data.meta,
        body: body.to_owned(),
        extra: data.snapshot,
    })
}

/// Takes `key` out of the unknown keys, as the type a newer build stores there.
fn take<T: serde::de::DeserializeOwned>(keys: &mut Extra, key: &str) -> Result<Option<T>, ()> {
    keys.remove(key)
        .map(|value| serde_json::from_value(value).map_err(|_err| ()))
        .transpose()
}

fn parent(front: &Front) -> Result<Option<PageId>, Why> {
    front
        .text("parent")?
        .map(|text| PageId::parse(&text).map_err(|_err| "the parent id is not valid"))
        .transpose()
}

fn rank(front: &Front) -> Result<Rank, Why> {
    front.text("rank")?.map_or_else(
        || Ok(Rank::initial()),
        |text| Rank::parse(&text).map_err(|_err| "the rank is not valid"),
    )
}
