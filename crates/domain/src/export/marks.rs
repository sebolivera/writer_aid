//! Reading marks in the backup: one JSON file at the root, beside the manifest.
//!
//! Added to format 1 (ADR 0015, additive): readers before 0.5 pass over files that are not
//! Markdown, so they import the pages and leave the marks out.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::ExportFile;
use crate::ids::{MarkId, PageId};
use crate::mark::{Anchor, Mark, MarkKind};
use crate::page::Extra;
use crate::time::Timestamp;

/// File name of the marks file, at the root of the export folder.
pub const MARKS_FILE: &str = "writer-aid-marks.json";

/// One mark as the backup holds it: times as ISO 8601 UTC text, ids as they were.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupMark {
    /// The mark's id in the exported vault.
    pub id: MarkId,
    /// The exported page it is about.
    pub page: PageId,
    /// What to do.
    pub kind: MarkKind,
    /// The writer's note.
    #[serde(default)]
    pub note: String,
    /// The passage.
    pub anchor: Anchor,
    /// When it was made.
    #[serde(default)]
    pub created: String,
    /// When it was last changed.
    #[serde(default)]
    pub updated: String,
    /// When it was dealt with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub done: Option<String>,
    /// A version sync kept as another mark.
    #[serde(default, skip_serializing_if = "core::ops::Not::not")]
    pub conflict: bool,
    /// Keys this version does not know.
    #[serde(flatten)]
    pub extra: Extra,
}

impl BackupMark {
    /// The mark as exported.
    pub fn of(mark: &Mark) -> Self {
        let iso = |time: Timestamp| time.to_iso().unwrap_or_default();
        Self {
            id: mark.id,
            page: mark.page,
            kind: mark.kind,
            note: mark.note.clone(),
            anchor: mark.anchor.clone(),
            created: iso(mark.created),
            updated: iso(mark.updated),
            done: mark.done.map(iso),
            conflict: mark.conflict,
            extra: mark.extra.clone(),
        }
    }

    /// The mark it describes, with its old ids; missing or unreadable times become `now`.
    pub fn into_mark(self, now: Timestamp) -> Mark {
        let created = Timestamp::parse_iso(&self.created).unwrap_or(now);
        Mark {
            id: self.id,
            page: self.page,
            kind: self.kind,
            note: self.note,
            anchor: self.anchor,
            created,
            updated: Timestamp::parse_iso(&self.updated).unwrap_or(created),
            done: self
                .done
                .map(|done| Timestamp::parse_iso(&done).unwrap_or(now)),
            conflict: self.conflict,
            extra: self.extra,
        }
    }
}

/// The marks file: `{"marks": [...]}`, kept as raw values so one bad mark spoils no other.
#[derive(Debug, Default, Serialize, Deserialize)]
struct MarksFile<T> {
    marks: Vec<T>,
}

/// The marks file for the marks of `exported` pages, in page then creation order; `None`
/// when there are none, so backups without marks stay as they were.
pub(super) fn render<'a>(
    marks: impl Iterator<Item = &'a Mark>,
    exported: &BTreeSet<PageId>,
) -> Option<(ExportFile, usize)> {
    let mut kept: Vec<&Mark> = marks.filter(|mark| exported.contains(&mark.page)).collect();
    if kept.is_empty() {
        return None;
    }
    kept.sort_by_key(|mark| (mark.page, mark.created, mark.id));
    let file = MarksFile {
        marks: kept.iter().map(|mark| BackupMark::of(mark)).collect(),
    };
    let text = serde_json::to_string_pretty(&file).ok()?;
    let content = format!("{text}\n");
    let path = MARKS_FILE.to_owned();
    Some((ExportFile { path, content }, kept.len()))
}

/// The marks a marks file holds, and how many entries could not be read (a newer kind, a
/// hand edit); `None` if the file itself is not a marks file.
pub(crate) fn read(text: &str) -> Option<(Vec<BackupMark>, usize)> {
    let file: MarksFile<serde_json::Value> = serde_json::from_str(text).ok()?;
    let total = file.marks.len();
    let marks: Vec<BackupMark> = file
        .marks
        .into_iter()
        .filter_map(|value| serde_json::from_value(value).ok())
        .collect();
    let bad = total - marks.len();
    Some((marks, bad))
}
