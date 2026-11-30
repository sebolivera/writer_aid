//! `snapshot.take`, `snapshot.list`, `snapshot.restore` and `draft.freeze`.

use wa_api::{ApiError, SnapshotInfo};
use wa_domain::{Behavior, Page, PageId, PageMeta, Snapshot, SnapshotId, count_words};

use crate::ctx::Ctx;
use crate::state::{State, fresh};

/// Freezes a page's current text and metadata under `label`.
pub(crate) fn take(cx: &mut Ctx<'_>, id: PageId, label: String) -> Result<SnapshotId, ApiError> {
    let page = cx.state.page(id)?;
    let snapshot = Snapshot {
        id: fresh()?,
        page: id,
        label,
        taken: cx.now,
        meta: page.meta.clone(),
        body: page.body.clone(),
    };
    let taken = snapshot.id;
    cx.put_snapshot(snapshot)?;
    Ok(taken)
}

/// A page's snapshots, newest first.
pub(crate) fn list(state: &State, id: PageId) -> Result<Vec<SnapshotInfo>, ApiError> {
    state.page(id)?;
    let mut found: Vec<&Snapshot> = state
        .snapshots
        .values()
        .filter(|snapshot| snapshot.page == id)
        .collect();
    found.sort_by(|a, b| b.taken.cmp(&a.taken).then_with(|| b.id.cmp(&a.id)));
    Ok(found
        .into_iter()
        .map(|snapshot| SnapshotInfo {
            id: snapshot.id,
            label: snapshot.label.clone(),
            taken: snapshot.taken,
            words: count_words(&snapshot.body),
        })
        .collect())
}

/// Puts back a snapshot's title, body, fields, status and synopsis, snapshotting first.
pub(crate) fn restore(cx: &mut Ctx<'_>, id: SnapshotId) -> Result<(), ApiError> {
    let snapshot = cx
        .state
        .snapshots
        .get(&id)
        .cloned()
        .ok_or(ApiError::NotFound)?;
    cx.state.page(snapshot.page)?;
    let label = format!("Before restoring “{}”", snapshot.label);
    take(cx, snapshot.page, label)?;
    let current = cx.state.page(snapshot.page)?;
    let meta = PageMeta {
        title: snapshot.meta.title,
        status: snapshot.meta.status,
        synopsis: snapshot.meta.synopsis,
        fields: snapshot.meta.fields,
        updated: cx.now,
        ..current.meta.clone()
    };
    cx.put_page(Page {
        id: snapshot.page,
        meta,
        body: snapshot.body,
    })
}

/// Snapshots every manuscript page not in the trash under one label; answers how many.
pub(crate) fn freeze(cx: &mut Ctx<'_>, label: &str) -> Result<u32, ApiError> {
    let ids: Vec<PageId> = cx
        .state
        .pages
        .values()
        .filter(|page| page.meta.trashed.is_none())
        .filter(|page| cx.state.behavior(&page.meta.kind) == Behavior::Manuscript)
        .map(|page| page.id)
        .collect();
    for id in &ids {
        take(cx, *id, label.to_owned())?;
    }
    Ok(u32::try_from(ids.len()).unwrap_or(u32::MAX))
}
