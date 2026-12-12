//! Backup edge cases: field keys that look like export keys, hand-edited files, the
//! manifest's format number, and parent cycles.

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use serde_json::{Value, json};
    use wa_domain::{
        BackupOptions, ExportScope, Extra, FieldKey, FieldValue, KindKey, MANIFEST_FILE, Page,
        PageId, PageMeta, Rank, Timestamp, export_backup, read_backup, rebind,
    };

    const NOW: Timestamp = Timestamp::from_millis(1_764_000_000_000);

    /// Keys the export writes or reads, and keys that look like its `field-` prefix.
    const LOOKALIKES: [&str; 17] = [
        "title",
        "kind",
        "status",
        "synopsis",
        "tags",
        "aliases",
        "id",
        "parent",
        "rank",
        "created",
        "updated",
        "writer-aid",
        "snapshot-of",
        "label",
        "taken",
        "field-title",
        "field-field-title",
    ];

    const fn id(number: u8) -> PageId {
        PageId::from_bytes([number; 16])
    }

    fn page(number: u8, title: &str, parent: Option<u8>) -> Page {
        let meta = PageMeta {
            kind: KindKey::new("note").unwrap(),
            title: title.to_owned(),
            parent: parent.map(id),
            rank: Rank::initial(),
            status: None,
            synopsis: String::new(),
            tags: Vec::new(),
            aliases: Vec::new(),
            fields: BTreeMap::new(),
            template: None,
            created: NOW,
            updated: NOW,
            trashed: None,
            story_date: None,
            calendar: None,
            extra: Extra::new(),
        };
        Page {
            id: id(number),
            meta,
            body: String::new(),
            extra: Extra::new(),
        }
    }

    fn file(path: &str, text: &str) -> (String, String) {
        (path.to_owned(), text.to_owned())
    }

    #[test]
    fn fields_named_like_export_keys_come_back_exactly() {
        let mut odd = page(1, "Odd", None);
        for (n, key) in LOOKALIKES.iter().enumerate() {
            let value = FieldValue::Text(format!("value {n}"));
            odd.meta.fields.insert(FieldKey::new(key).unwrap(), value);
        }
        let pages = BTreeMap::from([(odd.id, odd.clone())]);
        let options = BackupOptions {
            scope: &ExportScope::Vault,
            app_version: "9.9.9",
            now: NOW,
        };
        let written: Vec<(String, String)> = export_backup(&pages, &BTreeMap::new(), options)
            .into_iter()
            .map(|file| (file.path, file.content))
            .collect();
        let read = read_backup(&written, NOW);
        assert!(read.skipped.is_empty(), "{:?}", read.skipped);
        let same = BTreeMap::from([(odd.id, odd.id)]);
        let (back, _) = rebind(read, &same, &BTreeMap::new());
        assert_eq!(back, [odd], "every field back");
    }

    #[test]
    fn story_dates_and_calendars_come_back_where_older_builds_keep_unknown_keys() {
        let mut scene = page(1, "Dated", None);
        let date = json!({"start": {"day": -40, "time": "dawn", "later": 1}, "end": {"day": 2}});
        scene.meta.story_date = Some(serde_json::from_value(date).unwrap());
        let mut calendar = page(2, "Story calendar", None);
        calendar.meta.kind = KindKey::new("calendar").unwrap();
        let held = json!({"months": [{"name": "Thaw", "days": 30}], "weekdays": ["Moonday"]});
        calendar.meta.calendar = Some(serde_json::from_value(held).unwrap());
        let pages = BTreeMap::from([(scene.id, scene), (calendar.id, calendar)]);
        let options = BackupOptions {
            scope: &ExportScope::Vault,
            app_version: "9.9.9",
            now: NOW,
        };
        let written: Vec<(String, String)> = export_backup(&pages, &BTreeMap::new(), options)
            .into_iter()
            .map(|file| (file.path, file.content))
            .collect();
        let stored: Vec<Value> = written
            .iter()
            .flat_map(|(_, text)| text.lines())
            .filter_map(|line| serde_json::from_str(line.strip_prefix("writer-aid: ")?).ok())
            .collect();
        for key in ["story_date", "calendar"] {
            let kept = stored.iter().any(|one| one["meta"].get(key).is_some());
            assert!(kept, "{key} among the metadata's unknown keys");
        }
        let read = read_backup(&written, NOW);
        assert!(read.skipped.is_empty(), "{:?}", read.skipped);
        let same: BTreeMap<PageId, PageId> = pages.keys().map(|id| (*id, *id)).collect();
        let (back, _) = rebind(read, &same, &BTreeMap::new());
        let back: BTreeMap<PageId, Page> = back.into_iter().map(|p| (p.id, p)).collect();
        assert_eq!(back, pages, "exact");
    }

    #[test]
    fn a_page_with_a_snapshot_of_line_is_still_a_page() {
        let text = format!(
            "---\ntitle: \"Odd\"\nkind: \"note\"\nsnapshot-of: \"x\"\nid: \"{}\"\n---\nBody",
            id(1)
        );
        let read = read_backup(&[file("Notes/Odd.md", &text)], NOW);
        assert!(read.skipped.is_empty(), "{:?}", read.skipped);
        assert_eq!(read.pages.len(), 1, "read as a page");
    }

    #[test]
    fn hand_edited_files_with_a_bom_and_flow_lists_are_read() {
        let text = format!(
            "\u{feff}---\r\ntitle: Odd\r\nkind: note\r\nid: \"{}\"\r\ntags: [crew, \"a, b\", 'c']\r\n\
             aliases: []\r\n---\r\nBody",
            id(1)
        );
        let read = read_backup(&[file("Odd.md", &text)], NOW);
        assert!(read.skipped.is_empty(), "{:?}", read.skipped);
        let meta = &read.pages[0].page.meta;
        assert_eq!(meta.tags, ["crew", "a, b", "c"], "flow list");
        assert!(meta.aliases.is_empty(), "empty flow list");
    }

    #[test]
    fn the_format_number_is_read_on_its_own() {
        let newer = r#"{"writer-aid-export": 2, "scope": {"type": "kind", "kind": "x"}}"#;
        let read = read_backup(&[file(MANIFEST_FILE, newer)], NOW);
        assert_eq!((read.format, read.manifest), (Some(2), None), "newer");
        let damaged = read_backup(&[file(MANIFEST_FILE, "{")], NOW);
        assert_eq!(damaged.format, None, "damaged");
        assert_eq!(read_backup(&[], NOW).format, None, "missing");
    }

    #[test]
    fn parent_cycles_are_cut_at_the_first_file() {
        let pages = [
            page(1, "A", Some(2)),
            page(2, "B", Some(1)),
            page(3, "C", Some(3)),
            page(4, "D", Some(1)),
        ];
        let options = BackupOptions {
            scope: &ExportScope::Vault,
            app_version: "9.9.9",
            now: NOW,
        };
        let one = |page: &Page| {
            let alone = BTreeMap::from([(page.id, page.clone())]);
            let mut files = export_backup(&alone, &BTreeMap::new(), options).into_iter();
            let file = files.find(|file| file.path != MANIFEST_FILE).unwrap();
            (format!("{} {}", page.meta.title, file.path), file.content)
        };
        let files: Vec<(String, String)> = pages.iter().map(one).collect();
        let read = read_backup(&files, NOW);
        let same: BTreeMap<PageId, PageId> = pages.iter().map(|p| (p.id, p.id)).collect();
        let (back, _) = rebind(read, &same, &BTreeMap::new());
        let parents: Vec<(&str, Option<PageId>)> = back
            .iter()
            .map(|page| (page.meta.title.as_str(), page.meta.parent))
            .collect();
        assert_eq!(
            parents,
            [
                ("A", None),
                ("B", Some(id(1))),
                ("C", None),
                ("D", Some(id(1)))
            ],
            "the first file of each cycle becomes a top page"
        );
    }

    #[test]
    fn horizontal_rules_in_a_body_never_end_the_front_matter() {
        let mut first = page(1, "Rules", None);
        first.body = "---\nAfter a rule.\n---\n".to_owned();
        let mut second = page(2, "More", None);
        second.body = "Text\n---\n***\n___\n\n---".to_owned();
        let pages = BTreeMap::from([(first.id, first.clone()), (second.id, second.clone())]);
        let options = BackupOptions {
            scope: &ExportScope::Vault,
            app_version: "9.9.9",
            now: NOW,
        };
        let written: Vec<(String, String)> = export_backup(&pages, &BTreeMap::new(), options)
            .into_iter()
            .map(|file| (file.path, file.content))
            .collect();
        let read = read_backup(&written, NOW);
        assert!(read.skipped.is_empty(), "{:?}", read.skipped);
        let same = BTreeMap::from([(first.id, first.id), (second.id, second.id)]);
        let (mut back, _) = rebind(read, &same, &BTreeMap::new());
        back.sort_by_key(|page| page.id);
        assert_eq!(back, [first, second], "bodies back exactly, rules included");
    }
}
