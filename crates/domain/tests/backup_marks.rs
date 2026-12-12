//! Reading marks in the backup: written beside the manifest, read back exactly, rebound.

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use serde_json::json;
    use wa_domain::{
        Anchor, BackupOptions, ExportManifest, ExportScope, Extra, KindKey, MANIFEST_FILE,
        MARKS_FILE, Mark, MarkId, MarkKind, Page, PageId, PageMeta, Rank, Timestamp, export_backup,
        export_backup_marked, read_backup, rebind_marks,
    };

    const NOW: Timestamp = Timestamp::from_millis(1_764_000_000_000);

    type Pages = BTreeMap<PageId, Page>;

    const fn id(number: u8) -> PageId {
        PageId::from_bytes([number; 16])
    }

    fn page(number: u8, parent: Option<u8>, body: &str) -> Page {
        let meta = PageMeta {
            kind: KindKey::new("scene").unwrap(),
            title: format!("Scene {number}"),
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
            body: body.to_owned(),
            extra: Extra::new(),
        }
    }

    fn mark(number: u8, page: u8, kind: MarkKind, body: &str, quote: &str) -> Mark {
        let at = body.find(quote).unwrap();
        Mark {
            id: MarkId::from_bytes([number; 16]),
            page: id(page),
            kind,
            note: format!("note {number}"),
            anchor: Anchor::around(body, at..at + quote.len()).unwrap(),
            created: Timestamp::from_millis(NOW.millis() + i64::from(number)),
            updated: Timestamp::from_millis(NOW.millis() + 100),
            done: (number == 2).then_some(NOW),
            conflict: number == 3,
            extra: Extra::new(),
        }
    }

    fn world() -> (Pages, Vec<Mark>) {
        let one = "The sea came back. Dull.";
        let two = "Smoked fish in paper.";
        let pages: Pages = [page(1, None, one), page(2, Some(1), two)]
            .into_iter()
            .map(|p| (p.id, p))
            .collect();
        let mut later = mark(3, 2, MarkKind::Check, two, "Smoked fish");
        later.extra.insert("later".into(), json!(true));
        let marks = vec![
            mark(1, 1, MarkKind::Cut, one, "Dull."),
            mark(2, 1, MarkKind::Fix, one, "sea came"),
            later,
        ];
        (pages, marks)
    }

    fn export(pages: &Pages, marks: &[Mark], scope: &ExportScope) -> Vec<(String, String)> {
        let options = BackupOptions {
            scope,
            app_version: "9.9.9",
            now: NOW,
        };
        let refs: Vec<&Mark> = marks.iter().collect();
        let files = export_backup_marked(pages, &BTreeMap::new(), &refs, options);
        files.into_iter().map(|f| (f.path, f.content)).collect()
    }

    #[test]
    fn marks_read_back_exactly_and_are_counted() {
        let (pages, marks) = world();
        let files = export(&pages, &marks, &ExportScope::Vault);
        let read = read_backup(&files, NOW);
        assert!(read.skipped.is_empty(), "{:?}", read.skipped);
        assert_eq!(read.manifest.unwrap().marks, Some(3), "counted");
        let back: Vec<Mark> = read.marks.into_iter().map(|m| m.into_mark(NOW)).collect();
        assert_eq!(
            back, marks,
            "every key, done, conflict and unknown keys kept"
        );
    }

    #[test]
    fn a_part_holds_only_its_marks_and_none_means_no_file() {
        let (pages, marks) = world();
        let part = ExportScope::Pages { ids: vec![id(2)] };
        let files = export(&pages, &marks, &part);
        let read = read_backup(&files, NOW);
        assert_eq!(read.marks.len(), 1, "only the mark of page 2");
        let plain = export(&pages, &[], &ExportScope::Vault);
        assert!(plain.iter().all(|(path, _)| path != MARKS_FILE), "no file");
        let manifest = &plain
            .iter()
            .find(|(path, _)| path == MANIFEST_FILE)
            .unwrap()
            .1;
        assert!(!manifest.contains("\"marks\""), "manifest as before 0.5");
        let options = BackupOptions {
            scope: &ExportScope::Vault,
            app_version: "9.9.9",
            now: NOW,
        };
        let old: Vec<_> = export_backup(&pages, &BTreeMap::new(), options);
        let old: Vec<(String, String)> = old.into_iter().map(|f| (f.path, f.content)).collect();
        assert_eq!(old, plain, "export_backup is the unmarked backup");
    }

    #[test]
    fn rebinding_follows_new_page_ids_and_drops_the_others() {
        let (pages, marks) = world();
        let read = read_backup(&export(&pages, &marks, &ExportScope::Vault), NOW);
        let ids = BTreeMap::from([(id(1), id(41))]);
        let mark_ids: BTreeMap<MarkId, MarkId> = read
            .marks
            .iter()
            .map(|m| {
                let first = m.id.as_bytes().first().copied().unwrap();
                (m.id, MarkId::from_bytes([first + 50; 16]))
            })
            .collect();
        let rebound = rebind_marks(read.marks, &ids, &mark_ids, NOW);
        assert_eq!(rebound.len(), 2, "page 2 is not imported");
        assert!(rebound.iter().all(|m| m.page == id(41)), "new page id");
        let first = rebound.first().unwrap();
        assert_eq!(first.id, MarkId::from_bytes([51; 16]), "new mark id");
    }

    /// The vault's backup with its marks file replaced by `edit` of it.
    fn edited(edit: impl Fn(&str) -> String) -> Vec<(String, String)> {
        let (pages, marks) = world();
        let mut files = export(&pages, &marks, &ExportScope::Vault);
        for (path, content) in &mut files {
            if path == MARKS_FILE {
                *content = edit(content);
            }
        }
        files
    }

    #[test]
    fn bad_marks_are_named_once_and_the_rest_kept() {
        let files = edited(|text| {
            let mut value: serde_json::Value = serde_json::from_str(text).unwrap();
            value["marks"][0]["kind"] = json!("later_kind");
            value["marks"][1] = value["marks"][2].clone();
            value.to_string()
        });
        let read = read_backup(&files, NOW);
        assert_eq!(
            read.marks.len(),
            1,
            "a newer kind and a repeated id left out"
        );
        assert_eq!(read.skipped.len(), 1, "named once");
        assert!(read.skipped.iter().all(|s| s.file == MARKS_FILE));
    }

    #[test]
    fn a_damaged_marks_file_spoils_nothing_else() {
        let read = read_backup(&edited(|_| "{".to_owned()), NOW);
        assert!(read.marks.is_empty(), "damaged");
        let reasons: Vec<&str> = read.skipped.iter().map(|s| s.reason.as_str()).collect();
        assert_eq!(reasons, ["the marks file is damaged"]);
        assert_eq!(read.pages.len(), 2, "pages still read");
        let manifest: ExportManifest = read.manifest.unwrap();
        assert_eq!(manifest.marks, Some(3));
    }
}
