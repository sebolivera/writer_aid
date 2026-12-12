//! Snapshot tests for the Markdown export and the compiled manuscript, on a synthetic vault.

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use wa_domain::{
        FieldKey, FieldValue, KindKey, Page, PageId, PageMeta, Rank, Status, Timestamp,
        compile_manuscript, export_markdown, link_markup, starter_templates,
    };

    const NOW: Timestamp = Timestamp::from_millis(1_764_000_000_000);

    type Pages = BTreeMap<PageId, Page>;

    const fn id(number: u8) -> PageId {
        PageId::from_bytes([number; 16])
    }

    fn link(number: u8, label: Option<&str>) -> String {
        link_markup(id(number), label)
    }

    fn add<'a>(
        pages: &'a mut Pages,
        number: u8,
        kind: &str,
        title: &str,
        parent: Option<u8>,
    ) -> &'a mut Page {
        let parent = parent.map(id);
        let siblings = pages.values().filter(|page| page.meta.parent == parent);
        let rank = Rank::between(siblings.map(|page| &page.meta.rank).max(), None);
        let meta = PageMeta {
            kind: KindKey::new(kind).unwrap(),
            title: title.to_owned(),
            parent,
            rank,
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
            extra: BTreeMap::new(),
        };
        let page = Page {
            id: id(number),
            meta,
            body: String::new(),
            extra: wa_domain::Extra::new(),
        };
        pages.entry(id(number)).or_insert(page)
    }

    fn set(page: &mut Page, key: &str, value: FieldValue) {
        page.meta.fields.insert(FieldKey::new(key).unwrap(), value);
    }

    fn text(value: &str) -> FieldValue {
        FieldValue::Text(value.into())
    }

    fn manuscript(pages: &mut Pages) {
        add(pages, 10, "book", "The Salt Road", None).meta.synopsis = "A courier crosses.".into();
        add(pages, 11, "part", "Part One", Some(10)).meta.status = Some(Status::Draft);
        add(pages, 12, "chapter", "Arrival", Some(11)).body = "%% Open on the gate. %%".into();
        let scene = add(pages, 13, "scene", "Arrival", Some(12));
        scene.meta.status = Some(Status::Revised);
        let (haven, bram) = (link(30, None), link(31, Some("the captain")));
        scene.body =
            format!("Mira reached {haven} %%which gate?%% at dusk.\nShe asked {bram}, TK.\n");
        let maps = link(40, Some("old maps"));
        add(pages, 14, "scene", "The Inn", Some(12)).body =
            format!("It smelled of [[Smoke|smoke]] and {maps}.");
        add(pages, 15, "scene", "Cut scene", Some(12)).meta.trashed = Some(NOW);
        add(pages, 41, "scene", "Under the cut", Some(15)).body = "Never exported.".into();
        add(pages, 16, "scene", "Empty", Some(12));
        add(pages, 17, "chapter", "Night: Watch?", Some(11));
        let gone = link(99, None);
        add(pages, 18, "scene", "Watch", Some(17)).body = format!("No one slept. {gone} was gone.");
        add(pages, 19, "part", "Part Two", Some(10));
    }

    fn wiki(pages: &mut Pages) {
        let haven = add(pages, 30, "place", "Port Haven", None);
        haven.meta.aliases = vec!["the Haven".into()];
        set(haven, "region", text("South coast"));
        set(haven, "people", FieldValue::Links(vec![id(31), id(32)]));
        let bram = add(pages, 31, "character", "Bram Hollis", None);
        bram.meta.aliases = vec!["the captain".into()];
        bram.meta.tags = vec!["crew".into(), "old guard".into()];
        bram.body = format!(
            "Sails with {}.\n\n## Secrets\n\n%% He sold the map. %%\n",
            link(32, None)
        );
        set(bram, "role", FieldValue::Choice("Supporting".into()));
        set(bram, "age", FieldValue::Number(52));
        set(bram, "home", FieldValue::Link(id(30)));
        set(
            bram,
            "groups",
            FieldValue::Links(vec![id(33), id(40), id(99)]),
        );
        set(bram, "want", text("One more \"last\" run\\home"));
        set(bram, "title", text("Captain"));
        let mira = add(pages, 32, "character", "Mira Vos", None);
        set(mira, "role", FieldValue::Choice("Protagonist".into()));
        set(mira, "home", FieldValue::Link(id(99)));
        let guild = add(pages, 33, "lore", "The Salt Guild", None);
        set(guild, "category", FieldValue::Choice("Culture".into()));
        add(pages, 34, "note", "Mira Vos", None).body = "Ideas for [[Mira Vos]].".into();
        let title = "A very long working title that keeps going ".repeat(3);
        add(pages, 35, "note", &title, None).meta.synopsis = "Line one\nline \"two\"".into();
        add(pages, 36, "capture", "Overheard", None).body = "\"Salt keeps.\"".into();
        let guards = link(33, Some("the | guild]"));
        add(pages, 37, "dragon", "Old Smoky", None).body = format!("Guards {guards}.");
        add(pages, 40, "character", "Old Bram", None).meta.trashed = Some(NOW);
    }

    fn fixture() -> Pages {
        let templates = starter_templates(NOW).unwrap();
        let stable = templates.into_iter().zip(200..).map(|(mut page, number)| {
            page.id = id(number);
            (page.id, page)
        });
        let mut pages: Pages = stable.collect();
        manuscript(&mut pages);
        wiki(&mut pages);
        pages
    }

    #[test]
    fn markdown_export() {
        let files = export_markdown(&fixture());
        let distinct: BTreeSet<_> = files.iter().map(|file| file.path.to_lowercase()).collect();
        assert_eq!(distinct.len(), files.len(), "paths never collide");
        let leaked = files
            .iter()
            .any(|file| file.content.contains("Never exported"));
        assert!(!leaked, "pages under a trashed page are skipped");
        let mut rendered = String::new();
        for file in &files {
            rendered.extend([
                "==> ",
                file.path.as_str(),
                " <==\n",
                file.content.as_str(),
                "\n",
            ]);
        }
        insta::assert_snapshot!(rendered);
    }

    #[test]
    fn compiled_manuscript() {
        insta::assert_snapshot!(compile_manuscript(id(10), &fixture()));
    }

    #[test]
    fn compiling_a_trashed_or_missing_root_gives_nothing() {
        let pages = fixture();
        assert_eq!(compile_manuscript(id(15), &pages), "", "trashed root");
        assert_eq!(compile_manuscript(id(200), &pages), "", "missing root");
        let scene = compile_manuscript(id(18), &pages);
        assert_eq!(
            scene, "No one slept.  was gone.\n",
            "a scene alone, unknown link dropped"
        );
    }
}
