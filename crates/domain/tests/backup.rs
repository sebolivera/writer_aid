//! The backup export read back: exact pages and snapshots, scopes, and broken files.

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use serde_json::json;
    use wa_domain::{
        BackupOptions, ExportScope, Extra, FieldKey, FieldValue, KindKey, MANIFEST_FILE, Page,
        PageId, PageMeta, Rank, Snapshot, SnapshotId, Status, Timestamp, export_backup,
        link_markup, read_backup, rebind, starter_templates,
    };

    const NOW: Timestamp = Timestamp::from_millis(1_764_000_000_000);

    type Pages = BTreeMap<PageId, Page>;

    const fn id(number: u8) -> PageId {
        PageId::from_bytes([number; 16])
    }

    fn add<'a>(
        pages: &'a mut Pages,
        number: u8,
        kind: &str,
        title: &str,
        parent: Option<u8>,
    ) -> &'a mut Page {
        let meta = PageMeta {
            kind: KindKey::new(kind).unwrap(),
            title: title.to_owned(),
            parent: parent.map(id),
            rank: Rank::between(Some(&Rank::initial()), None),
            status: None,
            synopsis: String::new(),
            tags: Vec::new(),
            aliases: Vec::new(),
            fields: BTreeMap::new(),
            template: None,
            created: NOW,
            updated: Timestamp::from_millis(NOW.millis() + i64::from(number)),
            trashed: None,
            story_date: None,
            calendar: None,
            extra: Extra::new(),
        };
        let page = Page {
            id: id(number),
            meta,
            body: String::new(),
            extra: Extra::new(),
        };
        pages.entry(id(number)).or_insert(page)
    }

    fn vault() -> (Pages, BTreeMap<SnapshotId, Snapshot>) {
        let mut pages: Pages = starter_templates(NOW)
            .unwrap()
            .into_iter()
            .map(|p| (p.id, p))
            .collect();
        let book = add(&mut pages, 10, "book", "Salt: Road?", None);
        book.meta.synopsis = "Line\n\"two\"".into();
        let chapter = add(&mut pages, 11, "chapter", "Arrival", Some(10));
        chapter.meta.status = Some(Status::Draft);
        let scene = add(&mut pages, 12, "scene", "Arrival", Some(11));
        scene.body = format!(
            "See {} and {}.\n%% note %%",
            link_markup(id(30), None),
            link_markup(id(30), Some("him"))
        );
        let later = json!({"deep": [1]});
        scene.meta.extra.insert("later".into(), later);
        scene.extra.insert("outer".into(), json!(2));
        scene.meta.rank = Rank::parse("W").unwrap();
        let bram = add(&mut pages, 30, "character", "@Bram [Hollis]", None);
        bram.meta.tags = vec!["crew".into()];
        bram.meta.aliases = vec!["the captain".into()];
        let key = |name: &str| FieldKey::new(name).unwrap();
        bram.meta
            .fields
            .insert(key("home"), FieldValue::Link(id(12)));
        bram.meta.fields.insert(key("age"), FieldValue::Number(52));
        bram.body = "No trailing newline".into();
        add(&mut pages, 31, "note", "Gone", None).meta.trashed = Some(NOW);
        let mut snapshots = BTreeMap::new();
        for (number, label, page) in [(1, "Draft 1", 12), (2, "Draft 1", 12), (3, "Before", 30)] {
            let page = &pages[&id(page)];
            let snapshot = Snapshot {
                id: SnapshotId::from_bytes([number; 16]),
                page: page.id,
                label: label.into(),
                taken: Timestamp::from_millis(NOW.millis() + i64::from(number)),
                meta: page.meta.clone(),
                body: format!("old {}", link_markup(id(30), None)),
                extra: Extra::new(),
            };
            snapshots.insert(snapshot.id, snapshot);
        }
        (pages, snapshots)
    }

    fn files(
        pages: &Pages,
        snapshots: &BTreeMap<SnapshotId, Snapshot>,
        scope: &ExportScope,
    ) -> Vec<(String, String)> {
        let options = BackupOptions {
            scope,
            app_version: "9.9.9",
            now: NOW,
        };
        let files = export_backup(pages, snapshots, options).into_iter();
        files.map(|file| (file.path, file.content)).collect()
    }

    #[test]
    fn a_whole_vault_backup_reads_back_exactly() {
        let (pages, snapshots) = vault();
        let written = files(&pages, &snapshots, &ExportScope::Vault);
        let read = read_backup(&written, Timestamp::from_millis(0));
        assert!(read.skipped.is_empty(), "{:?}", read.skipped);
        let manifest = read.manifest.clone().unwrap();
        assert_eq!(
            (manifest.format, manifest.pages, manifest.snapshots),
            (1, 13, 3),
            "counted"
        );
        assert_eq!(manifest.exported, "2025-11-24T16:00:00.000Z", "dated");
        let same: BTreeMap<PageId, PageId> =
            read.pages.iter().map(|r| (r.page.id, r.page.id)).collect();
        let snaps: BTreeMap<SnapshotId, SnapshotId> = snapshots.keys().map(|s| (*s, *s)).collect();
        let (back, back_snapshots) = rebind(read, &same, &snaps);
        let live = pages.values().filter(|p| p.meta.trashed.is_none());
        assert_eq!(back.len(), live.count(), "every live page");
        for page in back {
            assert_eq!(&page, &pages[&page.id], "{} is exact", page.meta.title);
        }
        let back_snapshots: BTreeMap<SnapshotId, Snapshot> =
            back_snapshots.into_iter().map(|s| (s.id, s)).collect();
        assert_eq!(back_snapshots, snapshots, "snapshots exact");
    }

    #[test]
    fn snapshots_sit_next_to_their_page() {
        let (pages, snapshots) = vault();
        let written = files(&pages, &snapshots, &ExportScope::Vault);
        let paths: Vec<&str> = written
            .iter()
            .map(|(path, _)| path.as_str())
            .filter(|p| p.contains(".snapshots/"))
            .collect();
        assert_eq!(
            paths,
            [
                "Characters/@Bram Hollis.snapshots/01 Before.md",
                "Manuscript/01 Salt Road/01 Arrival/01 Arrival (2).snapshots/01 Draft 1.md",
                "Manuscript/01 Salt Road/01 Arrival/01 Arrival (2).snapshots/02 Draft 1.md",
            ],
            "numbered in taking order"
        );
        assert!(
            written.iter().any(|(path, _)| path == MANIFEST_FILE),
            "manifest at the root"
        );
    }

    #[test]
    fn a_subtree_or_some_pages_hold_only_those() {
        let (pages, snapshots) = vault();
        let chapter = files(&pages, &snapshots, &ExportScope::Subtree { root: id(11) });
        let names: Vec<&str> = chapter.iter().map(|(path, _)| path.as_str()).collect();
        assert_eq!(
            names,
            [
                "Manuscript/01 Arrival/01 Arrival (2).md",
                "Manuscript/01 Arrival/01 Arrival (2).snapshots/01 Draft 1.md",
                "Manuscript/01 Arrival/01 Arrival (2).snapshots/02 Draft 1.md",
                "Manuscript/01 Arrival/01 Arrival.md",
                MANIFEST_FILE,
            ],
            "the chapter, its scene and the scene's snapshots"
        );
        let scene = &chapter[0].1;
        assert!(
            scene.contains("See @Bram [Hollis] and him."),
            "links out become text: {scene}"
        );
        let one = files(
            &pages,
            &snapshots,
            &ExportScope::Pages {
                ids: vec![id(30), id(31)],
            },
        );
        assert_eq!(
            one.len(),
            3,
            "a live page, its snapshot, the manifest; never the trash"
        );
        assert!(
            one[2].1.contains("\"type\": \"pages\""),
            "scope in the manifest"
        );
    }

    #[test]
    fn broken_files_are_named_and_the_rest_is_read() {
        let (pages, snapshots) = vault();
        let mut written = files(&pages, &snapshots, &ExportScope::Subtree { root: id(11) });
        let copy = written[0].clone();
        written.push(("Z copy.md".into(), copy.1.clone()));
        written.push(("notes.txt".into(), "x".into()));
        written.push(("Plain.md".into(), "# just text".into()));
        written.push(("Cut.md".into(), copy.1.replace("\n---\n", "\n")));
        written.push((
            "Bad.md".into(),
            copy.1
                .replace("rank: \"V\"", "rank: \"0\"")
                .replace(&id(12).to_string(), "x"),
        ));
        written.push(("Snap.md".into(), "---\nsnapshot-of: \"x\"\n---\n".into()));
        let read = read_backup(&written, NOW);
        let skipped: Vec<(&str, &str)> = read
            .skipped
            .iter()
            .map(|s| (s.file.as_str(), s.reason.as_str()))
            .collect();
        assert_eq!(
            skipped,
            [
                ("Bad.md", "the id is not valid"),
                ("Cut.md", "no front matter"),
                ("Plain.md", "no front matter"),
                ("Snap.md", "the snapshot's page id is not valid"),
                ("Z copy.md", "another file has its id"),
                ("notes.txt", "not a Markdown file"),
            ],
            "each named, with a reason"
        );
        assert_eq!(
            (read.pages.len(), read.snapshots.len()),
            (2, 2),
            "the rest is read"
        );
    }
}
