//! Plain-text export: Obsidian-compatible Markdown files, the backup, and the compiled manuscript.
//!
//! Layout of [`export_markdown`] (format 1, ADR 0015):
//! - binder pages go under `Manuscript/` as `NN Title.md`, numbered by rank among
//!   siblings; a page with children becomes a folder `NN Title/` holding its own
//!   `NN Title.md` (a folder note) and its children;
//! - template pages go under `Templates/`, other pages under a folder named after
//!   their kind's template title (`Characters/`), or after the kind key;
//! - names drop `/ \ : * ? " < > | # ^ [ ]`, keep at most 80 characters and never
//!   repeat across the export, ignoring case (` (2)` is added), so a link
//!   `[[name]]` always finds one file;
//! - trashed pages, and pages under a trashed page, are left out.
//!
//! [`export_backup`] adds, for the pages its scope covers, each snapshot as
//! `<page folder>/<page name>.snapshots/NN label.md`, and the manifest [`MANIFEST_FILE`];
//! [`export_backup_marked`] also their reading marks, in [`MARKS_FILE`].

mod compile;
mod data;
mod front;
mod manifest;
mod marks;
mod paths;
mod snapshots;
mod tree;
mod yaml;

use std::collections::{BTreeMap, BTreeSet};

pub use self::compile::compile_manuscript;
pub(crate) use self::data::{CALENDAR, KEY as DATA_KEY, PageData, STORY_DATE, SnapshotData};
pub(crate) use self::front::clean as link_text;
pub(crate) use self::manifest::FORMAT_KEY;
pub use self::manifest::{EXPORT_FORMAT, ExportManifest, ExportScope, MANIFEST_FILE};
pub(crate) use self::marks::read as read_marks;
pub use self::marks::{BackupMark, MARKS_FILE};
pub(crate) use self::snapshots::OF_KEY as SNAPSHOT_OF_KEY;
use crate::ids::{PageId, SnapshotId};
use crate::mark::Mark;
use crate::page::{Extra, Page};
use crate::snapshot::Snapshot;
use crate::time::Timestamp;

/// One exported file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExportFile {
    /// Relative path inside the export folder, using `/`.
    pub path: String,
    /// File contents.
    pub content: String,
}

/// What a backup covers and how it is labelled.
#[derive(Clone, Copy, Debug)]
pub struct BackupOptions<'a> {
    /// The pages it covers.
    pub scope: &'a ExportScope,
    /// Version of the app writing it.
    pub app_version: &'a str,
    /// When it is written.
    pub now: Timestamp,
}

/// Every live page as Markdown with YAML front matter, sorted by path.
///
/// Front matter holds title, kind, status, synopsis, tags, aliases and the sheet
/// fields in template order (link fields as `"[[name]]"`), then `id`, `parent`, `rank`,
/// `created`, `updated` and, when there is any, `writer-aid`: the exact sheet values,
/// template and unknown keys as one line of JSON. Id links become `[[name]]` or
/// `[[name|text]]`, where `name` is the target's file name and `text` its label
/// or title; links to pages left out become plain text. Title links and comments
/// are kept as written. Values are JSON, which YAML reads the same way.
pub fn export_markdown(pages: &BTreeMap<PageId, Page>) -> Vec<ExportFile> {
    let none = BTreeMap::new();
    let (mut files, _exported) = build(pages, &none, &ExportScope::Vault);
    files.sort_by(|left, right| left.path.cmp(&right.path));
    files
}

/// The pages `options.scope` covers as [`export_markdown`] writes them, their snapshots and
/// the manifest, sorted by path. Importing it into an empty vault gives the same pages.
pub fn export_backup(
    pages: &BTreeMap<PageId, Page>,
    snapshots: &BTreeMap<SnapshotId, Snapshot>,
    options: BackupOptions<'_>,
) -> Vec<ExportFile> {
    export_backup_marked(pages, snapshots, &[], options)
}

/// [`export_backup`] with the `marks` (live ones, open or done) of the pages it covers.
pub fn export_backup_marked(
    pages: &BTreeMap<PageId, Page>,
    snapshots: &BTreeMap<SnapshotId, Snapshot>,
    marks: &[&Mark],
    options: BackupOptions<'_>,
) -> Vec<ExportFile> {
    let (mut files, exported) = build(pages, snapshots, options.scope);
    let snapshot_files = files
        .iter()
        .filter(|file| file.content.contains(SNAPSHOT_MARK))
        .count();
    let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    let manifest = ExportManifest {
        format: EXPORT_FORMAT,
        app_version: options.app_version.to_owned(),
        exported: options.now.to_iso().unwrap_or_default(),
        scope: options.scope.clone(),
        pages: count(files.len() - snapshot_files),
        snapshots: count(snapshot_files),
        marks: None,
        note: manifest::NOTE.to_owned(),
        extra: Extra::new(),
    };
    let mut manifest = manifest;
    if let Some((file, marked)) = marks::render(marks.iter().copied(), &exported) {
        manifest.marks = Some(count(marked));
        files.push(file);
    }
    let text = serde_json::to_string_pretty(&manifest).unwrap_or_default();
    files.push(ExportFile {
        path: MANIFEST_FILE.to_owned(),
        content: format!("{text}\n"),
    });
    files.sort_by(|left, right| left.path.cmp(&right.path));
    files
}

/// The line that marks a snapshot file's front matter.
const SNAPSHOT_MARK: &str = "\nsnapshot-of: ";

/// Page files of `scope`, then snapshot files of those pages; and the pages written.
fn build(
    pages: &BTreeMap<PageId, Page>,
    snapshots: &BTreeMap<SnapshotId, Snapshot>,
    scope: &ExportScope,
) -> (Vec<ExportFile>, BTreeSet<PageId>) {
    let vault = tree::Vault::scoped(pages, scope);
    let places = paths::assign(&vault);
    let links = front::Links::new(pages, &places);
    let mut files: Vec<ExportFile> = places
        .iter()
        .filter_map(|(id, place)| {
            let page = pages.get(id)?;
            let content = front::render(page, vault.spec(page), &links);
            Some(ExportFile {
                path: place.path(),
                content,
            })
        })
        .collect();
    files.extend(snapshots::render(snapshots, &places, &links));
    (files, places.keys().copied().collect())
}
