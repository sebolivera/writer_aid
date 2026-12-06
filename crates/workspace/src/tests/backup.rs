//! `export.backup` and `import.files`: new ids, structure, links, snapshots, nothing overwritten.

use std::collections::BTreeMap;

use serde_json::{Value, json};
use wa_api::ApiError;
use wa_domain::{FieldValue, LinkTarget, Page, PageId, find_links};

use super::{Ws, call, create, fresh, id_of, ok, pid, set_meta, write};

/// The backup of `scope` as `[path, content]` pairs.
fn backup(ws: &mut Ws, scope: &Value) -> Value {
    ok(ws, "export.backup", json!({ "scope": scope }))["files"].clone()
}

fn import(ws: &mut Ws, files: &Value, parent: Option<PageId>) -> Result<Value, ApiError> {
    call(
        ws,
        "import.files",
        json!({"files": files, "parent": parent}),
    )
}

/// The one page titled `title` that is not in `before`.
fn added(ws: &Ws, before: &BTreeMap<PageId, Page>, title: &str) -> Page {
    let mut found = ws
        .state
        .pages
        .values()
        .filter(|page| page.meta.title == title && !before.contains_key(&page.id));
    let page = found.next().unwrap().clone();
    assert!(found.next().is_none(), "one new {title}");
    page
}

#[test]
fn a_subtree_comes_back_as_new_pages_beside_the_old_ones() {
    let mut ws = fresh();
    let book = pid(&ws, "My Book");
    let files = backup(&mut ws, &json!({"type": "subtree", "root": book}));
    let before = ws.state.pages.clone();
    let report = import(&mut ws, &files, None).unwrap();
    assert_eq!(
        (report["pages"].clone(), report["snapshots"].clone()),
        (json!(3), json!(0)),
        "counts"
    );
    assert_eq!(report["skipped"], json!([]), "nothing skipped");
    for (id, page) in &before {
        assert_eq!(&ws.state.pages[id], page, "existing pages untouched");
    }
    let (new_book, chapter, scene) = (
        added(&ws, &before, "My Book"),
        added(&ws, &before, "Chapter 1"),
        added(&ws, &before, "Scene 1"),
    );
    assert_eq!(
        report["first"],
        json!(new_book.id),
        "the top page is answered"
    );
    assert_eq!(new_book.meta.parent, None, "at the top level");
    assert!(
        new_book.meta.rank > before[&book].meta.rank,
        "after the old book"
    );
    assert_eq!(chapter.meta.parent, Some(new_book.id), "structure kept");
    assert_eq!(scene.meta.parent, Some(chapter.id), "structure kept");
    assert_eq!(
        ws.store().pages.len(),
        ws.state.pages.len(),
        "every page stored"
    );
}

#[test]
fn an_import_goes_last_under_the_chosen_parent() {
    let mut ws = fresh();
    let book = pid(&ws, "My Book");
    let chapter = id_of(&ws, "Chapter 1");
    let files = backup(&mut ws, &json!({"type": "subtree", "root": chapter}));
    let old_rank = ws.state.pages[&pid(&ws, "Chapter 1")].meta.rank.clone();
    let before = ws.state.pages.clone();
    import(&mut ws, &files, Some(book)).unwrap();
    let copy = added(&ws, &before, "Chapter 1");
    assert_eq!(copy.meta.parent, Some(book), "under the chosen parent");
    assert!(copy.meta.rank > old_rank, "after its siblings");
    assert_eq!(
        added(&ws, &before, "Scene 1").meta.parent,
        Some(copy.id),
        "kept inside"
    );
    let trashed = json!({"id": book});
    ok(&mut ws, "page.trash", trashed);
    let refused = import(&mut ws, &files, Some(book));
    assert!(matches!(refused, Err(ApiError::Invalid(_))), "{refused:?}");
    let missing = import(&mut ws, &files, Some(PageId::from_bytes([9; 16])));
    assert_eq!(missing, Err(ApiError::NotFound), "unknown parent");
}

/// A vault with Mira (home: Scene 1), Scene 1 linking to her twice and a snapshot of it,
/// imported into itself; answers the new Mira and the new Scene 1.
fn linked_copy() -> (Ws, Page, Page) {
    let mut ws = fresh();
    let mira = create(&mut ws, "character", "Mira", &Value::Null);
    let scene = id_of(&ws, "Scene 1");
    let fields = json!({"home": {"type": "link", "value": scene}});
    set_meta(&mut ws, &mira, "Mira", &[], &fields);
    let to = mira.as_str().unwrap();
    write(
        &mut ws,
        &scene,
        &format!("Meet [[@{to}|her]] and [[@{to}]]."),
    );
    let label = json!({"id": scene, "label": "Draft 1"});
    ok(&mut ws, "snapshot.take", label);
    let files = backup(&mut ws, &json!({"type": "vault"}));
    let before = ws.state.pages.clone();
    let report = import(&mut ws, &files, None).unwrap();
    assert_eq!(report["snapshots"], json!(1), "the snapshot came along");
    let copies = (added(&ws, &before, "Mira"), added(&ws, &before, "Scene 1"));
    (ws, copies.0, copies.1)
}

fn targets(body: &str) -> Vec<LinkTarget> {
    find_links(body)
        .into_iter()
        .map(|link| link.target)
        .collect()
}

#[test]
fn links_and_sheets_follow_the_new_ids() {
    let (_ws, mira, scene) = linked_copy();
    let to_mira = LinkTarget::Page(mira.id);
    assert_eq!(
        targets(&scene.body),
        [to_mira.clone(), to_mira],
        "body links"
    );
    assert!(scene.body.contains("|her]]"), "label kept: {}", scene.body);
    let home = mira.meta.fields.values().next();
    assert_eq!(home, Some(&FieldValue::Link(scene.id)), "sheet link");
}

#[test]
fn snapshots_follow_their_page() {
    let (ws, mira, scene) = linked_copy();
    let mut found = ws.state.snapshots.values().filter(|s| s.page == scene.id);
    let snapshot = found.next().unwrap();
    assert!(found.next().is_none(), "one snapshot");
    let first = targets(&snapshot.body).into_iter().next();
    assert_eq!(
        first,
        Some(LinkTarget::Page(mira.id)),
        "snapshot links follow"
    );
    assert_eq!(
        snapshot.meta.parent, scene.meta.parent,
        "snapshot metadata follows"
    );
}

#[test]
fn templates_the_vault_has_are_kept_and_reported() {
    let mut ws = fresh();
    let files = backup(&mut ws, &json!({"type": "vault"}));
    let report = import(&mut ws, &files, None).unwrap();
    let skipped = report["skipped"].as_array().unwrap();
    assert_eq!(skipped.len(), 9, "the nine starter templates");
    let reason = skipped[0]["reason"].as_str().unwrap();
    assert_eq!(
        reason, "the vault already has a template for this kind",
        "reason"
    );
    assert!(
        skipped[0]["file"]
            .as_str()
            .unwrap()
            .starts_with("Templates/"),
        "by file name"
    );
    assert_eq!(report["pages"], json!(3), "book, chapter and scene");
}

#[test]
fn broken_files_are_skipped_by_name_and_the_rest_imported() {
    let mut ws = fresh();
    let book = id_of(&ws, "My Book");
    let mut files = backup(&mut ws, &json!({"type": "subtree", "root": book}));
    let list = files.as_array_mut().unwrap();
    list.push(json!(["Broken.md", "---\ntitle: \"x\"\n---\n"]));
    list.push(json!(["Binary.md", "\u{0}"]));
    let report = import(&mut ws, &files, None).unwrap();
    let names: Vec<&str> = report["skipped"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["file"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["Binary.md", "Broken.md"], "named");
    assert_eq!(report["pages"], json!(3), "the rest is imported");
}

#[test]
fn a_newer_export_is_refused_whole() {
    let mut ws = fresh();
    let files = json!([
        ["writer-aid-export.json", "{\"writer-aid-export\": 2}"],
        [
            "A.md",
            "---\ntitle: \"A\"\nkind: \"note\"\nid: \"00000000000000000000000001\"\n---\n"
        ],
    ]);
    let count = ws.state.pages.len();
    let refused = import(&mut ws, &files, None);
    assert!(matches!(refused, Err(ApiError::Invalid(_))), "{refused:?}");
    assert_eq!(ws.state.pages.len(), count, "nothing added");
}

#[test]
fn a_failed_write_stops_with_whole_pages_only() {
    let mut ws = fresh();
    let book = id_of(&ws, "My Book");
    let files = backup(&mut ws, &json!({"type": "subtree", "root": book}));
    let count = ws.state.pages.len();
    ws.store_mut().accept_only = Some(1);
    let failed = import(&mut ws, &files, None);
    assert!(matches!(failed, Err(ApiError::Storage(_))), "{failed:?}");
    assert_eq!(
        ws.state.pages.len(),
        count + 1,
        "the parent was written first, whole"
    );
    assert_eq!(
        ws.store().pages.len(),
        ws.state.pages.len(),
        "memory matches the store"
    );
}
