//! `binder.tree`, `wiki.list`, `page.get` and `page.create`.

use serde_json::{Value, json};
use wa_api::ApiError;
use wa_domain::PageId;

use super::{NOW, call, create, fresh, id_of, ok, titles};

fn summary(id: &Value, title: &str, kind: &str, status: &Value) -> Value {
    json!({
        "id": id, "title": title, "kind": kind, "status": status,
        "synopsis": "", "words": 0, "updated": NOW.millis(),
    })
}

#[test]
fn binder_shows_the_starter_book() {
    let mut ws = fresh();
    let tree = ok(&mut ws, "binder.tree", Value::Null);
    let scene = json!({
        "page": summary(&id_of(&ws, "Scene 1"), "Scene 1", "scene", &json!("idea")),
        "children": [],
    });
    let chapter = json!({
        "page": summary(&id_of(&ws, "Chapter 1"), "Chapter 1", "chapter", &Value::Null),
        "children": [scene],
    });
    let book = json!({
        "page": summary(&id_of(&ws, "My Book"), "My Book", "book", &Value::Null),
        "children": [chapter],
    });
    assert_eq!(tree, json!([book]), "one book, one chapter, one scene");
}

#[test]
fn binder_leaves_out_trash_and_other_kinds() {
    let mut ws = fresh();
    let book = id_of(&ws, "My Book");
    create(&mut ws, "character", "Iris", &book);
    let chapter = id_of(&ws, "Chapter 1");
    ok(&mut ws, "page.trash", json!({"id": chapter}));
    let tree = ok(&mut ws, "binder.tree", Value::Null);
    assert_eq!(titles(&tree, "page"), ["My Book"], "only the book is left");
    assert_eq!(
        tree[0]["children"],
        json!([]),
        "the trashed chapter is gone"
    );
}

#[test]
fn wiki_lists_bible_note_and_template_kinds() {
    let mut ws = fresh();
    let groups = ok(&mut ws, "wiki.list", Value::Null);
    let labels: Vec<&str> = groups
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|group| group["label"].as_str())
        .collect();
    let expected = ["Characters", "Places", "Lore", "Notes", "Templates"];
    assert_eq!(labels, expected, "bible kinds, notes, then templates");
    assert_eq!(groups[0]["icon"], "person", "icon comes from the template");
    assert_eq!(
        groups[0]["behavior"], "bible",
        "behavior comes from the template"
    );
    let templates = groups[4]["pages"].as_array().map(Vec::len);
    assert_eq!(templates, Some(9), "every starter template");
}

#[test]
fn wiki_sorts_pages_by_title() {
    let mut ws = fresh();
    create(&mut ws, "character", "Zed", &Value::Null);
    create(&mut ws, "character", "amy", &Value::Null);
    let groups = ok(&mut ws, "wiki.list", Value::Null);
    let names = titles(&groups[0]["pages"], "");
    assert_eq!(names, ["amy", "Zed"], "case does not matter");
}

#[test]
fn get_answers_crumbs_root_first() {
    let mut ws = fresh();
    let scene = id_of(&ws, "Scene 1");
    let view = ok(&mut ws, "page.get", json!({"id": scene}));
    assert_eq!(
        titles(&view["crumbs"], ""),
        ["My Book", "Chapter 1"],
        "root first"
    );
    assert_eq!(
        view["page"]["meta"]["status"], "idea",
        "new scenes are ideas"
    );
    let missing = json!({"id": PageId::from_bytes([9; 16])});
    let answer = call(&mut ws, "page.get", missing);
    assert_eq!(answer, Err(ApiError::NotFound), "unknown id");
}

#[test]
fn create_uses_the_skeleton_and_places_after_a_sibling() {
    let mut ws = fresh();
    let chapter = id_of(&ws, "Chapter 1");
    create(&mut ws, "scene", "Scene 3", &chapter);
    let first = id_of(&ws, "Scene 1");
    let after = json!({"kind": "scene", "title": "Scene 2", "parent": chapter, "after": first});
    let id = ok(&mut ws, "page.create", after);
    assert!(
        id.as_str().is_some_and(|text| text.len() == 26),
        "answers the new id"
    );
    let tree = ok(&mut ws, "binder.tree", Value::Null);
    let scenes = titles(&tree[0]["children"][0]["children"], "page");
    assert_eq!(
        scenes,
        ["Scene 1", "Scene 2", "Scene 3"],
        "placed right after Scene 1"
    );
    let iris = create(&mut ws, "character", "Iris", &Value::Null);
    let view = ok(&mut ws, "page.get", json!({"id": iris}));
    let skeleton = "## Appearance\n\n## Voice\n\n## Arc\n\n## Secrets\n";
    assert_eq!(
        view["page"]["body"], skeleton,
        "body starts from the template"
    );
}

#[test]
fn create_refuses_bad_placement() {
    let mut ws = fresh();
    let unknown = json!(PageId::from_bytes([9; 16]));
    let orphan = json!({"kind": "scene", "title": "", "parent": unknown, "after": null});
    let answer = call(&mut ws, "page.create", orphan);
    assert_eq!(answer, Err(ApiError::NotFound), "unknown parent");
    let first = id_of(&ws, "Scene 1");
    let stranger = json!({"kind": "scene", "title": "", "parent": null, "after": first});
    let not_sibling = call(&mut ws, "page.create", stranger);
    assert!(
        matches!(not_sibling, Err(ApiError::Invalid(_))),
        "after must be a sibling"
    );
    let bad_kind = json!({"kind": "Not A Key", "title": "", "parent": null, "after": null});
    let bad_key = call(&mut ws, "page.create", bad_kind);
    assert!(
        matches!(bad_key, Err(ApiError::Invalid(_))),
        "kind keys are validated"
    );
}
