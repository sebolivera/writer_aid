//! Export fixtures bring their metadata back: status, synopsis, tags, aliases, sheet fields
//! (links by the title they point at), parents, snapshots and templates.

use std::collections::{BTreeMap, BTreeSet};

use wa_api::saving::CONFLICT_TAG;
use wa_api::{AllTitles, GetPage, ImportFromFolder, ListSnapshots};
use wa_domain::{FieldValue, Page, PageId, PageMeta, ReadBackup, Timestamp, read_backup};

use super::export::exports;
use super::root;
use crate::import::read_folder;
use crate::tests::Device;

/// Files of the fixture whose text holds `needle` at the start of a line or anywhere.
fn files_with(files: &[(String, String)], needle: &str) -> usize {
    let found = files.iter().filter(|(_, text)| {
        let front = text.split("\n---").next().unwrap_or_default();
        front.lines().any(|line| line.starts_with(needle))
            || needle.starts_with('"') && front.contains(needle)
    });
    found.count()
}

/// The fixture as written, checked against its raw text so the reader cannot hide a loss.
fn read_fixture(name: &str) -> (ReadBackup, Vec<(String, String)>) {
    let files = read_folder(&root().join(name)).unwrap().files;
    let read = read_backup(&files, Timestamp::from_millis(0));
    assert!(read.skipped.is_empty(), "{name}: {:?}", read.skipped);
    let pages = || read.pages.iter().map(|r| &r.page.meta);
    let counts = [
        ("status:", pages().filter(|m| m.status.is_some()).count()),
        (
            "synopsis:",
            pages().filter(|m| !m.synopsis.is_empty()).count(),
        ),
        ("tags:", pages().filter(|m| !m.tags.is_empty()).count()),
        (
            "aliases:",
            pages().filter(|m| !m.aliases.is_empty()).count(),
        ),
        (
            "writer-aid: {\"fields\"",
            pages().filter(|m| !m.fields.is_empty()).count(),
        ),
        (
            "\"template\":{",
            pages().filter(|m| m.template.is_some()).count(),
        ),
        ("label:", read.snapshots.len()),
    ];
    for (needle, count) in counts {
        let page_files: Vec<(String, String)> = files
            .iter()
            .filter(|(path, _)| needle == "label:" || !path.contains(".snapshots/"))
            .cloned()
            .collect();
        assert_eq!(
            files_with(&page_files, needle),
            count,
            "{name}: every {needle} read"
        );
        assert!(count > 0, "{name}: the fixture holds {needle}");
    }
    (read, files)
}

/// Sheet fields with links shown as the titles they point at.
fn shown(page: &Page, titles: &BTreeMap<PageId, String>) -> BTreeMap<String, String> {
    let title = |id: &PageId| titles.get(id).cloned().unwrap_or_default();
    let fields = page.meta.fields.iter().map(|(key, value)| {
        let value = match value {
            FieldValue::Link(id) => title(id),
            FieldValue::Links(ids) => ids.iter().map(title).collect::<Vec<_>>().join(" | "),
            FieldValue::Text(_) | FieldValue::Number(_) | FieldValue::Choice(_) => {
                serde_json::to_string(value).unwrap()
            },
        };
        (key.as_str().to_owned(), value)
    });
    fields.collect()
}

/// The tags an imported page got, less the conflict tag every imported story calendar gets.
fn imported_tags(old: &PageMeta, got: &PageMeta) -> Vec<String> {
    let mut tags = got.tags.clone();
    if old.calendar.is_some() {
        tags.retain(|tag| tag != CONFLICT_TAG || old.tags.contains(tag));
    }
    tags
}

/// The pages an import of fixture `name` added to `device`.
fn imported(device: &Device, name: &str) -> Vec<Page> {
    let titles = || device.ask(&AllTitles).unwrap().into_iter();
    let before: BTreeSet<PageId> = titles().map(|t| t.id).collect();
    let path = root().join(name).to_str().unwrap().to_owned();
    device
        .ask(&ImportFromFolder { path, parent: None })
        .unwrap();
    titles()
        .filter(|t| !before.contains(&t.id))
        .map(|t| device.ask(&GetPage { id: t.id }).unwrap().page)
        .collect()
}

/// Titles by id.
fn titles<'a>(pages: impl Iterator<Item = &'a Page>) -> BTreeMap<PageId, String> {
    pages.map(|p| (p.id, p.meta.title.clone())).collect()
}

/// The snapshots of `id` in `device`, as labels and times, sorted.
fn snapshots_of(device: &Device, id: PageId) -> Vec<(String, Timestamp)> {
    let listed = device.ask(&ListSnapshots { id }).unwrap().into_iter();
    let mut taken: Vec<(String, Timestamp)> = listed.map(|s| (s.label, s.taken)).collect();
    taken.sort();
    taken
}

#[test]
fn every_export_fixture_brings_its_metadata_back() {
    for name in exports() {
        let (read, _files) = read_fixture(&name);
        let (device, _words) = Device::created();
        let new = imported(&device, &name);
        let old_titles = titles(read.pages.iter().map(|r| &r.page));
        let new_titles = titles(new.iter());
        let mut by_key = BTreeMap::new();
        for page in &new {
            let fresh = by_key.insert((page.meta.kind.clone(), page.meta.title.clone()), page);
            assert!(fresh.is_none(), "{name}: titles are unique per kind");
        }
        let parent =
            |p: Option<PageId>, titles: &BTreeMap<PageId, String>| titles.get(&p?).cloned();
        let pages = read.pages.iter().map(|r| &r.page);
        for old in pages.filter(|p| p.meta.template.is_none()) {
            let got = by_key[&(old.meta.kind.clone(), old.meta.title.clone())];
            let what = format!("{name}: {}", old.meta.title);
            let (o, g) = (&old.meta, &got.meta);
            let tags = imported_tags(o, g);
            assert_eq!(
                (&g.status, &g.synopsis, &tags, &g.aliases),
                (&o.status, &o.synopsis, &o.tags, &o.aliases),
                "{what}"
            );
            assert_eq!(
                (g.created, g.updated, &g.extra),
                (o.created, o.updated, &o.extra),
                "{what}: times"
            );
            assert_eq!(
                shown(got, &new_titles),
                shown(old, &old_titles),
                "{what}: fields"
            );
            assert_eq!(
                parent(g.parent, &new_titles),
                parent(o.parent, &old_titles),
                "{what}: parent"
            );
            let mut written: Vec<(String, Timestamp)> = read
                .snapshots
                .iter()
                .filter(|s| s.snapshot.page == old.id)
                .map(|s| (s.snapshot.label.clone(), s.snapshot.taken))
                .collect();
            written.sort();
            assert_eq!(snapshots_of(&device, got.id), written, "{what}: snapshots");
        }
    }
}
