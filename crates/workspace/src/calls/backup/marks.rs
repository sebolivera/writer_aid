//! Reading marks in and out of the plain-text backup (ADR 0015, ADR 0019).

use std::collections::BTreeMap;

use wa_api::ApiError;
use wa_domain::{BackupMark, Mark, MarkRecord, PageId, Timestamp, rebind_marks};

use crate::ctx::Ctx;
use crate::state::State;

/// Every live mark of the vault, open or done; the export keeps those of its pages.
pub(super) fn live(state: &State) -> Vec<&Mark> {
    let marks = state.marks.values().filter_map(|record| match record {
        MarkRecord::Live(mark) => Some(&**mark),
        MarkRecord::Gone(_) => None,
    });
    marks.collect()
}

/// The marks read from a backup, on the pages `ids` maps (old id to new), with new ids.
pub(super) fn rebound(
    marks: Vec<BackupMark>,
    ids: &BTreeMap<PageId, PageId>,
    now: Timestamp,
) -> Result<Vec<Mark>, ApiError> {
    let ours = marks
        .into_iter()
        .filter(|mark| ids.contains_key(&mark.page));
    let ours: Vec<BackupMark> = ours.collect();
    let mark_ids = super::new_ids(ours.iter().map(|mark| mark.id))?;
    Ok(rebind_marks(ours, ids, &mark_ids, now))
}

/// Writes the marks, after their pages.
pub(super) fn write(cx: &mut Ctx<'_>, marks: Vec<Mark>) -> Result<(), ApiError> {
    for mark in marks {
        cx.put_mark(MarkRecord::Live(Box::new(mark)))?;
    }
    Ok(())
}
