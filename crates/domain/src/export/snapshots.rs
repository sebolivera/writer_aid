//! Snapshot files: one Markdown file per snapshot, in a folder next to its page's file.

use std::collections::{BTreeMap, BTreeSet};

use super::ExportFile;
use super::data::{self, SnapshotData};
use super::front::{Links, rewrite};
use super::paths::{Place, claim};
use super::yaml::{json, quote, scalar, time};
use crate::ids::{PageId, SnapshotId};
use crate::snapshot::Snapshot;

/// Front matter key naming the page a snapshot belongs to; it marks a snapshot file.
pub(crate) const OF_KEY: &str = "snapshot-of";
/// Ending of the folder holding a page's snapshots: `<stem>.snapshots/`.
const FOLDER_END: &str = ".snapshots";

/// A file per snapshot of an exported page, named `NN label.md` in taking order; names
/// never repeat a page's or another snapshot's, ignoring case.
pub(super) fn render(
    snapshots: &BTreeMap<SnapshotId, Snapshot>,
    places: &BTreeMap<PageId, Place>,
    links: &Links<'_>,
) -> Vec<ExportFile> {
    let mut used: BTreeSet<String> = places.values().map(|p| p.stem.to_lowercase()).collect();
    let mut by_page: BTreeMap<PageId, Vec<&Snapshot>> = BTreeMap::new();
    for snapshot in snapshots.values() {
        if places.contains_key(&snapshot.page) {
            by_page.entry(snapshot.page).or_default().push(snapshot);
        }
    }
    let mut files = Vec::new();
    for (page, mut taken) in by_page {
        let Some(place) = places.get(&page) else {
            continue;
        };
        taken.sort_by_key(|snapshot| (snapshot.taken, snapshot.id));
        let width = taken.len().to_string().len().max(2);
        for (index, snapshot) in taken.into_iter().enumerate() {
            let prefix = format!("{:0width$} ", index + 1);
            let stem = claim(&mut used, &prefix, &snapshot.label);
            files.push(ExportFile {
                path: format!("{}/{}{FOLDER_END}/{stem}.md", place.dir, place.stem),
                content: file(snapshot, links),
            });
        }
    }
    files
}

/// Front matter (title, page, label, time, id, then the exact metadata), then the body.
fn file(snapshot: &Snapshot, links: &Links<'_>) -> String {
    let mut out = String::from("---\n");
    scalar(&mut out, "title", &quote(&snapshot.meta.title));
    scalar(&mut out, OF_KEY, &quote(&snapshot.page.to_string()));
    scalar(&mut out, "label", &quote(&snapshot.label));
    time(&mut out, "taken", snapshot.taken);
    scalar(&mut out, "id", &quote(&snapshot.id.to_string()));
    let stored = SnapshotData {
        meta: snapshot.meta.clone(),
        snapshot: snapshot.extra.clone(),
    };
    json(&mut out, data::KEY, &stored);
    out.push_str("---\n");
    out.push_str(&rewrite(&snapshot.body, links));
    out
}
