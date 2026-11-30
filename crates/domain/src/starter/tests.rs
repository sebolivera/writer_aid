use super::starter_templates;
use crate::kind::{Behavior, FieldType, builtin, template_for};
use crate::page::Page;
use crate::slug::{FieldKey, KindKey};
use crate::time::Timestamp;

fn templates() -> Vec<Page> {
    starter_templates(Timestamp::from_millis(1_700_000_000_000)).unwrap()
}

fn kind(key: &str) -> KindKey {
    KindKey::new(key).unwrap()
}

#[test]
fn one_template_per_builtin_kind() {
    let summary: Vec<_> = templates()
        .iter()
        .map(|page| {
            let spec = page.meta.template.as_ref().unwrap();
            (
                spec.kind.as_str().to_owned(),
                page.meta.title.clone(),
                spec.icon.clone(),
                spec.behavior,
            )
        })
        .collect();
    let expected = [
        (builtin::BOOK, "Books", "menu_book", Behavior::Manuscript),
        (builtin::PART, "Parts", "bookmark", Behavior::Manuscript),
        (
            builtin::CHAPTER,
            "Chapters",
            "article",
            Behavior::Manuscript,
        ),
        (builtin::SCENE, "Scenes", "segment", Behavior::Manuscript),
        (builtin::CHARACTER, "Characters", "person", Behavior::Bible),
        (builtin::PLACE, "Places", "location_on", Behavior::Bible),
        (builtin::LORE, "Lore", "auto_stories", Behavior::Bible),
        (builtin::NOTE, "Notes", "sticky_note_2", Behavior::Note),
        (builtin::CAPTURE, "Inbox", "inbox", Behavior::Capture),
    ]
    .map(|(key, title, icon, behavior)| {
        (key.to_owned(), title.to_owned(), icon.to_owned(), behavior)
    });
    assert_eq!(
        summary, expected,
        "kinds, plural titles, icons and behaviors"
    );
}

#[test]
fn templates_are_well_formed_pages() {
    let pages = templates();
    for (first, second) in pages.iter().zip(pages.iter().skip(1)) {
        assert!(
            first.meta.rank < second.meta.rank,
            "ranks keep the listed order"
        );
        assert_ne!(first.id, second.id, "ids are fresh");
    }
    for page in &pages {
        assert_eq!(page.meta.kind, kind(builtin::TEMPLATE), "template kind");
        assert_eq!(page.meta.created, page.meta.updated, "created now");
        for field in &page.meta.template.as_ref().unwrap().fields {
            assert_eq!(
                FieldKey::new(field.key.as_str()).as_ref(),
                Ok(&field.key),
                "valid field key"
            );
        }
    }
    for key in [
        builtin::BOOK,
        builtin::PART,
        builtin::LORE,
        builtin::CAPTURE,
        builtin::TEMPLATE,
    ] {
        assert_eq!(kind(key).as_str(), key, "built-in kind keys are valid");
    }
}

#[test]
fn sheets_have_the_documented_fields() {
    let pages = templates();
    let sheet = |key: &str| {
        let page = template_for(&pages, &kind(key)).unwrap();
        let fields = &page.meta.template.as_ref().unwrap().fields;
        let summary: Vec<_> = fields
            .iter()
            .map(|field| (field.key.to_string(), field.ty.clone()))
            .collect();
        (summary, page.body.clone())
    };
    let link = |to: &str| Some(kind(to));
    let (character, body) = sheet(builtin::CHARACTER);
    let roles = ["Protagonist", "Antagonist", "Supporting", "Minor"]
        .map(str::to_owned)
        .to_vec();
    let expected = vec![
        ("role".to_owned(), FieldType::Choice { options: roles }),
        ("age".to_owned(), FieldType::Number),
        (
            "home".to_owned(),
            FieldType::Link {
                kind: link(builtin::PLACE),
            },
        ),
        ("groups".to_owned(), FieldType::Links { kind: None }),
        ("want".to_owned(), FieldType::Text),
        ("fear".to_owned(), FieldType::Text),
    ];
    assert_eq!(character, expected, "character sheet");
    assert!(body.contains("## Secrets"), "character skeleton");
    let (place, _) = sheet(builtin::PLACE);
    assert_eq!(
        place.get(1).map(|field| field.1.clone()),
        Some(FieldType::Links {
            kind: link("character")
        }),
        "people"
    );
    let (lore, _) = sheet(builtin::LORE);
    assert_eq!(lore.len(), 1, "lore has a category only");
    let (scene, scene_body) = sheet(builtin::SCENE);
    assert!(
        scene.is_empty() && scene_body.is_empty(),
        "scenes start blank"
    );
}

#[test]
fn template_for_prefers_live_templates() {
    let mut pages = templates();
    let mut trashed = pages[4].clone();
    trashed.meta.trashed = Some(Timestamp::from_millis(5));
    trashed.meta.title = "Old characters".to_owned();
    pages.insert(0, trashed);
    let found = template_for(&pages, &kind(builtin::CHARACTER)).unwrap();
    assert_eq!(found.meta.title, "Characters", "live template wins");
    pages.remove(5);
    let fallback = template_for(&pages, &kind(builtin::CHARACTER)).unwrap();
    assert_eq!(
        fallback.meta.title, "Old characters",
        "trashed template is the fallback"
    );
    assert!(
        template_for(&pages, &kind("dragon")).is_none(),
        "unknown kind"
    );
}
