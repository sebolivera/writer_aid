//! Reading a backup export (ADR 0015) back: what each file held, and what was skipped.
//!
//! [`read_backup`] parses files without touching ids; [`rebind`] gives the pages and
//! snapshots it kept their new ids, and turns `[[name]]` links into id links;
//! [`rebind_marks`] does the same for the reading marks.

mod cycles;
mod front;
mod links;
mod read;

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use self::links::Targets;
use crate::export::{
    BackupMark, ExportManifest, FORMAT_KEY, MANIFEST_FILE, MARKS_FILE, SNAPSHOT_OF_KEY, read_marks,
};
use crate::ids::{MarkId, PageId, SnapshotId};
use crate::mark::Mark;
use crate::page::Page;
use crate::snapshot::Snapshot;
use crate::time::Timestamp;

/// A file an import left out, and why (fixed words, never the writer's text).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkippedFile {
    /// Path inside the export folder, using `/`.
    pub file: String,
    /// Why it was left out.
    pub reason: String,
}

/// A page file read back: its path, its name (links name it) and the page with its old ids.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadPage {
    /// Path inside the export folder.
    pub file: String,
    /// File name without `.md`.
    pub stem: String,
    /// The page as exported; `body` still holds `[[name]]` links.
    pub page: Page,
}

/// A snapshot file read back: its path and the snapshot with its old ids.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadSnapshot {
    /// Path inside the export folder.
    pub file: String,
    /// The snapshot as exported; `page` is the id its page had.
    pub snapshot: Snapshot,
}

/// Everything a backup export held that could be read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReadBackup {
    /// The manifest's `writer-aid-export` number, read on its own; `None` if the manifest is
    /// missing or has no readable number.
    pub format: Option<u32>,
    /// The manifest, if it is a valid format 1 manifest.
    pub manifest: Option<ExportManifest>,
    /// Page files, in path order; ids are unique.
    pub pages: Vec<ReadPage>,
    /// Snapshot files, in path order; ids are unique.
    pub snapshots: Vec<ReadSnapshot>,
    /// Reading marks of the marks file, with their old ids; ids are unique.
    pub marks: Vec<BackupMark>,
    /// Files left out.
    pub skipped: Vec<SkippedFile>,
}

/// Reads export files (relative `/` paths and contents). Never fails: what cannot be read
/// is listed in [`ReadBackup::skipped`]. Missing times become `now`.
pub fn read_backup(files: &[(String, String)], now: Timestamp) -> ReadBackup {
    let mut sorted: Vec<&(String, String)> = files.iter().collect();
    sorted.sort_by(|left, right| left.0.cmp(&right.0));
    let mut backup = ReadBackup::default();
    let (mut pages, mut snapshots) = (BTreeSet::new(), BTreeSet::new());
    for (path, text) in sorted {
        match read_file(path, text, now) {
            Ok(Read::Manifest(format, manifest)) => {
                backup.format = format;
                backup.manifest = manifest.map(|manifest| *manifest);
            },
            Ok(Read::Marks(marks, bad)) => {
                let mut seen = BTreeSet::new();
                backup.marks = marks.into_iter().filter(|m| seen.insert(m.id)).collect();
                if bad > 0 {
                    skip(&mut backup, path, "some marks could not be read");
                }
            },
            Ok(Read::Page(read)) if pages.insert(read.page.id) => backup.pages.push(read),
            Ok(Read::Snapshot(snapshot)) if snapshots.insert(snapshot.id) => {
                let file = path.clone();
                backup.snapshots.push(ReadSnapshot { file, snapshot });
            },
            Ok(Read::Page(_) | Read::Snapshot(_)) => {
                skip(&mut backup, path, "another file has its id");
            },
            Err(why) => skip(&mut backup, path, why),
        }
    }
    backup
}

/// The pages of `backup` that `ids` maps and their snapshots that `snapshot_ids` maps, with new ids.
///
/// Parents, sheet links and body links between them follow. A parent not mapped is dropped
/// (the page becomes a root), and so is the parent of the first page of each parent cycle; sheet links to pages not mapped keep their old id, for the
/// caller to keep or drop; body links to them stay as written.
pub fn rebind(
    backup: ReadBackup,
    ids: &BTreeMap<PageId, PageId>,
    snapshot_ids: &BTreeMap<SnapshotId, SnapshotId>,
) -> (Vec<Page>, Vec<Snapshot>) {
    let kept = backup.pages.iter().filter_map(|read| {
        let new = *ids.get(&read.page.id)?;
        Some((
            read.stem.as_str(),
            read.page.id,
            new,
            read.page.meta.title.as_str(),
        ))
    });
    let targets = Targets::new(kept);
    let pages = backup.pages.into_iter().filter_map(|read| {
        let mut page = read.page;
        page.id = targets.id(page.id)?;
        page.meta = targets.meta(page.meta);
        page.body = targets.body(&page.body);
        Some(page)
    });
    let mut pages: Vec<Page> = pages.collect();
    cycles::cut(&mut pages);
    let snapshots = backup.snapshots.into_iter().filter_map(|read| {
        let mut snapshot = read.snapshot;
        snapshot.id = *snapshot_ids.get(&snapshot.id)?;
        snapshot.page = targets.id(snapshot.page)?;
        snapshot.meta = targets.meta(snapshot.meta);
        snapshot.body = targets.body(&snapshot.body);
        Some(snapshot)
    });
    (pages, snapshots.collect())
}

/// The marks of pages `ids` maps, with those new page ids and the new mark ids of
/// `mark_ids`; other marks are left out. Missing times become `now`.
pub fn rebind_marks(
    marks: Vec<BackupMark>,
    ids: &BTreeMap<PageId, PageId>,
    mark_ids: &BTreeMap<MarkId, MarkId>,
    now: Timestamp,
) -> Vec<Mark> {
    let rebound = marks.into_iter().filter_map(|mark| {
        let page = *ids.get(&mark.page)?;
        let id = *mark_ids.get(&mark.id)?;
        Some(Mark {
            id,
            page,
            ..mark.into_mark(now)
        })
    });
    rebound.collect()
}

/// What one file held.
enum Read {
    Manifest(Option<u32>, Option<Box<ExportManifest>>),
    Marks(Vec<BackupMark>, usize),
    Page(ReadPage),
    Snapshot(Snapshot),
}

fn read_file(path: &str, text: &str, now: Timestamp) -> Result<Read, front::Why> {
    if path == MANIFEST_FILE {
        let json: Option<serde_json::Value> = serde_json::from_str(text).ok();
        let format = json
            .as_ref()
            .and_then(|json| json.get(FORMAT_KEY)?.as_u64())
            .and_then(|number| u32::try_from(number).ok());
        let manifest = json.and_then(|json| serde_json::from_value(json).ok());
        return Ok(Read::Manifest(format, manifest.map(Box::new)));
    }
    if path == MARKS_FILE {
        let (marks, bad) = read_marks(text).ok_or("the marks file is damaged")?;
        return Ok(Read::Marks(marks, bad));
    }
    let name = path.rsplit('/').next().unwrap_or(path);
    let stem = name.strip_suffix(".md").ok_or("not a Markdown file")?;
    let (front, body) = front::split(text).ok_or("no front matter")?;
    if front.has(SNAPSHOT_OF_KEY) && !front.has("kind") {
        return read::snapshot(&front, body, now).map(Read::Snapshot);
    }
    let page = read::page(&front, body, now)?;
    Ok(Read::Page(ReadPage {
        file: path.to_owned(),
        stem: stem.to_owned(),
        page,
    }))
}

fn skip(backup: &mut ReadBackup, file: &str, reason: &str) {
    backup.skipped.push(SkippedFile {
        file: file.to_owned(),
        reason: reason.to_owned(),
    });
}
