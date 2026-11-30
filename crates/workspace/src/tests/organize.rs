//! `page.move`, `page.trash`, `page.restore`, `page.purge` and `pages.titles`.

use serde_json::{Value, json};
use wa_api::ApiError;

use super::{DAY, NOW, Ws, at, call, call_at, create, fresh, id_of, ok, pid, reopened, titles};

fn scenes(ws: &mut Ws) -> Vec<String> {
    let tree = ok(ws, "binder.tree", Value::Null);
    titles(&tree[0]["children"][0]["children"], "page")
}

fn roots(ws: &mut Ws) -> Vec<String> {
    titles(&ok(ws, "binder.tree", Value::Null), "page")
}

#[test]
fn move_places_before_a_sibling_or_last() {
    let mut ws = fresh();
    let chapter = id_of(&ws, "Chapter 1");
    create(&mut ws, "scene", "Two", &chapter);
    let moved = create(&mut ws, "scene", "Three", &chapter);
    let first = json!({"id": moved, "parent": chapter, "before": id_of(&ws, "Scene 1")});
    assert_eq!(
        ok(&mut ws, "page.move", first),
        Value::Null,
        "a move answers nothing"
    );
    assert_eq!(scenes(&mut ws), ["Three", "Scene 1", "Two"], "now first");
    let book = id_of(&ws, "My Book");
    ok(
        &mut ws,
        "page.move",
        json!({"id": moved, "parent": book, "before": null}),
    );
    let under_book = ok(&mut ws, "binder.tree", Value::Null);
    let children = titles(&under_book[0]["children"], "page");
    assert_eq!(children, ["Chapter 1", "Three"], "last under the book");
    ok(
        &mut ws,
        "page.move",
        json!({"id": moved, "parent": null, "before": null}),
    );
    assert_eq!(
        roots(&mut ws),
        ["My Book", "Three"],
        "a scene can be a root"
    );
}

#[test]
fn move_refuses_cycles_and_strangers() {
    let mut ws = fresh();
    let book = id_of(&ws, "My Book");
    let chapter = id_of(&ws, "Chapter 1");
    let scene = id_of(&ws, "Scene 1");
    let cases = [
        json!({"id": book, "parent": scene, "before": null}),
        json!({"id": book, "parent": book, "before": null}),
        json!({"id": scene, "parent": chapter, "before": scene}),
        json!({"id": scene, "parent": chapter, "before": book}),
        json!({"id": scene, "parent": null, "before": chapter}),
    ];
    for case in cases {
        let refused = call(&mut ws, "page.move", case);
        assert!(
            matches!(refused, Err(ApiError::Invalid(_))),
            "refused: {refused:?}"
        );
    }
    assert_eq!(scenes(&mut ws), ["Scene 1"], "nothing moved");
}

#[test]
fn trash_takes_descendants_and_restore_brings_them_back() {
    let mut ws = fresh();
    let chapter = id_of(&ws, "Chapter 1");
    let writes = ws.store().writes;
    ok(&mut ws, "page.trash", json!({"id": chapter}));
    assert_eq!(ws.store().writes, writes + 2, "one file per trashed page");
    let scene = id_of(&ws, "Scene 1");
    let view = ok(&mut ws, "page.get", json!({"id": scene}));
    assert_eq!(
        view["page"]["meta"]["trashed"],
        NOW.millis(),
        "descendants go too"
    );
    let stuck = call(
        &mut ws,
        "page.move",
        json!({"id": chapter, "parent": null, "before": null}),
    );
    assert!(
        matches!(stuck, Err(ApiError::Invalid(_))),
        "trashed pages do not move"
    );
    ok(&mut ws, "page.restore", json!({"id": chapter}));
    assert_eq!(scenes(&mut ws), ["Scene 1"], "both are back");
    ok(&mut ws, "page.restore", json!({"id": chapter}));
    assert_eq!(
        scenes(&mut ws),
        ["Scene 1"],
        "restoring a live page changes nothing"
    );
}

#[test]
fn restore_leaves_pages_trashed_earlier() {
    let mut ws = fresh();
    let chapter = id_of(&ws, "Chapter 1");
    let scene = id_of(&ws, "Scene 1");
    call_at(&mut ws, "page.trash", json!({"id": scene}), at(-DAY)).unwrap();
    ok(&mut ws, "page.trash", json!({"id": chapter}));
    ok(&mut ws, "page.restore", json!({"id": chapter}));
    assert_eq!(
        scenes(&mut ws),
        Vec::<String>::new(),
        "the scene was trashed on its own"
    );
    ok(&mut ws, "page.restore", json!({"id": scene}));
    assert_eq!(scenes(&mut ws), ["Scene 1"], "and comes back on its own");
}

#[test]
fn restoring_under_a_trashed_parent_shows_a_root() {
    let mut ws = fresh();
    let chapter = id_of(&ws, "Chapter 1");
    ok(&mut ws, "page.trash", json!({"id": chapter}));
    let scene = id_of(&ws, "Scene 1");
    ok(&mut ws, "page.restore", json!({"id": scene}));
    assert_eq!(
        roots(&mut ws),
        ["My Book", "Scene 1"],
        "its parent is hidden, it is not"
    );
}

#[test]
fn purge_needs_the_trash_and_leaves_tombstones() {
    let mut ws = fresh();
    let chapter = id_of(&ws, "Chapter 1");
    let live = call(&mut ws, "page.purge", json!({"id": chapter}));
    assert!(
        matches!(live, Err(ApiError::Invalid(_))),
        "live pages are not purged"
    );
    let scene = pid(&ws, "Scene 1");
    ok(&mut ws, "page.trash", json!({"id": chapter}));
    ok(&mut ws, "page.purge", json!({"id": chapter}));
    assert_eq!(
        ws.store().tombstones.len(),
        2,
        "chapter and scene leave tombstones"
    );
    assert!(
        ws.store().tombstones.contains_key(&scene),
        "the scene went with it"
    );
    let now_gone = call(&mut ws, "page.get", json!({"id": chapter}));
    assert_eq!(now_gone, Err(ApiError::NotFound), "purged pages are gone");
    let mut again = reopened(&ws);
    let still_gone = call(&mut again, "page.get", json!({"id": chapter}));
    assert_eq!(
        still_gone,
        Err(ApiError::NotFound),
        "and stay gone after unlock"
    );
}

#[test]
fn titles_list_live_pages_in_title_order() {
    let mut ws = fresh();
    create(&mut ws, "character", "anna", &Value::Null);
    let scene = id_of(&ws, "Scene 1");
    ok(&mut ws, "page.trash", json!({"id": scene}));
    let entries = ok(&mut ws, "pages.titles", Value::Null);
    let names = titles(&entries, "");
    let mut sorted = names.clone();
    sorted.sort_by_key(|name| name.to_lowercase());
    assert_eq!(names, sorted, "title order, ignoring case");
    assert_eq!(
        names.first().map(String::as_str),
        Some("anna"),
        "new pages are listed"
    );
    assert!(
        !names.iter().any(|name| name == "Scene 1"),
        "trashed pages are not"
    );
    assert_eq!(entries[0]["kind"], "character", "entries carry the kind");
    assert_eq!(entries[0]["aliases"], json!([]), "and the aliases");
}
