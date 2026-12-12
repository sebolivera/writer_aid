//! `mark.add`, `mark.edit`, `mark.done`, `mark.delete` and `mark.page`: marks never change
//! a page's text (ADR 0019).

use wa_api::{AddMark, ApiError, EditMark, MarkSpan, SetMarkDone};
use wa_domain::{Anchor, Extra, Mark, MarkId, MarkRecord, MarkTombstone, PageId};

use crate::ctx::Ctx;
use crate::state::{State, fresh, invalid};

/// Longest note, in bytes.
const MAX_NOTE: usize = 4000;

/// Marks `call.from..call.to` of a live page.
pub(crate) fn add(cx: &mut Ctx<'_>, call: &AddMark) -> Result<MarkId, ApiError> {
    let page = cx.state.live(call.page)?;
    let range = offset(call.from)..offset(call.to);
    let anchor = Anchor::around(&page.body, range)
        .ok_or_else(|| invalid("select a passage of the text, up to a few paragraphs"))?;
    let mark = Mark {
        id: fresh()?,
        page: call.page,
        kind: call.kind,
        note: note(&call.note)?,
        anchor,
        created: cx.now,
        updated: cx.now,
        done: None,
        conflict: false,
        extra: Extra::new(),
    };
    let id = mark.id;
    cx.put_mark(MarkRecord::Live(Box::new(mark)))?;
    Ok(id)
}

/// Changes a mark's kind and note.
pub(crate) fn edit(cx: &mut Ctx<'_>, call: &EditMark) -> Result<(), ApiError> {
    let mut mark = live(cx.state, call.id)?.clone();
    mark.kind = call.kind;
    mark.note = note(&call.note)?;
    mark.updated = cx.now;
    cx.put_mark(MarkRecord::Live(Box::new(mark)))
}

/// Marks a mark done, or open again; no write if nothing changes.
pub(crate) fn done(cx: &mut Ctx<'_>, call: &SetMarkDone) -> Result<(), ApiError> {
    let mut mark = live(cx.state, call.id)?.clone();
    if mark.done.is_some() == call.done {
        return Ok(());
    }
    mark.done = call.done.then_some(cx.now);
    mark.updated = cx.now;
    cx.put_mark(MarkRecord::Live(Box::new(mark)))
}

/// Replaces a mark by the marker of its deletion.
pub(crate) fn delete(cx: &mut Ctx<'_>, id: MarkId) -> Result<(), ApiError> {
    let page = live(cx.state, id)?.page;
    let gone = MarkTombstone {
        id,
        page,
        deleted: cx.now,
        extra: Extra::new(),
    };
    cx.put_mark(MarkRecord::Gone(Box::new(gone)))
}

/// The open marks of a page that are found in its text now, in text order.
pub(crate) fn spans(state: &State, page: PageId) -> Result<Vec<MarkSpan>, ApiError> {
    let body = &state.page(page)?.body;
    let mut found: Vec<MarkSpan> = state
        .marks
        .values()
        .filter_map(|record| match record {
            MarkRecord::Live(mark) if mark.page == page && mark.done.is_none() => {
                let at = mark.anchor.locate(body)?;
                Some(MarkSpan {
                    id: mark.id,
                    kind: mark.kind,
                    note: mark.note.clone(),
                    from: u32::try_from(at.start).ok()?,
                    to: u32::try_from(at.end).ok()?,
                })
            },
            MarkRecord::Live(_) | MarkRecord::Gone(_) => None,
        })
        .collect();
    found.sort_by_key(|span| (span.from, span.to, span.id));
    Ok(found)
}

/// The live mark `id`.
fn live(state: &State, id: MarkId) -> Result<&Mark, ApiError> {
    match state.marks.get(&id) {
        Some(MarkRecord::Live(mark)) => Ok(mark),
        Some(MarkRecord::Gone(_)) | None => Err(ApiError::NotFound),
    }
}

fn note(text: &str) -> Result<String, ApiError> {
    if text.len() > MAX_NOTE {
        return Err(invalid("that note is too long"));
    }
    Ok(text.trim().to_owned())
}

fn offset(at: u32) -> usize {
    usize::try_from(at).unwrap_or(usize::MAX)
}
