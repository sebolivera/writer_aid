//! `snapshot.take`, `snapshot.list`, `snapshot.restore` and `draft.freeze`.

use serde_json::{Value, json};
use wa_api::ApiError;
use wa_domain::{PageId, SnapshotId};

use super::{at, call, call_at, create, fresh, id_of, ok, seen, write};

fn labels(list: &Value) -> Vec<&str> {
    list.as_array()
        .unwrap()
        .iter()
        .filter_map(|info| info["label"].as_str())
        .collect()
}

#[test]
fn snapshots_are_listed_newest_first() {
    let mut ws = fresh();
    let scene = id_of(&ws, "Scene 1");
    write(&mut ws, &scene, "One two.");
    let first = ok(
        &mut ws,
        "snapshot.take",
        json!({"id": scene, "label": "first"}),
    );
    assert!(
        first.as_str().is_some_and(|id| id.len() == 26),
        "answers the snapshot id"
    );
    write(&mut ws, &scene, "One two three four.");
    let second = json!({"id": scene, "label": "second"});
    call_at(&mut ws, "snapshot.take", second, at(1_000)).unwrap();
    let list = ok(&mut ws, "snapshot.list", json!({"id": scene}));
    assert_eq!(labels(&list), ["second", "first"], "newest first");
    let oldest = json!({"id": first, "label": "first", "taken": super::NOW.millis(), "words": 2});
    assert_eq!(list[1], oldest, "id, label, time and words");
    assert_eq!(
        ws.store().snapshots.len(),
        2,
        "each snapshot is its own file"
    );
}

#[test]
fn restoring_puts_back_the_text_and_keeps_the_present() {
    let mut ws = fresh();
    let scene = id_of(&ws, "Scene 1");
    write(&mut ws, &scene, "Old text.");
    let old = ok(
        &mut ws,
        "snapshot.take",
        json!({"id": scene, "label": "first"}),
    );
    let meta = json!({"title": "Renamed", "status": "final", "synopsis": "new", "tags": ["kept"],
        "aliases": [], "fields": {}});
    let args = seen(&ws, json!({"id": scene, "meta": meta}));
    ok(&mut ws, "page.save_details", args);
    write(&mut ws, &scene, "New text that replaced it.");
    let restore = json!({"snapshot": old});
    call_at(&mut ws, "snapshot.restore", restore, at(1_000)).unwrap();
    let view = ok(&mut ws, "page.get", json!({"id": scene}));
    assert_eq!(view["page"]["body"], "Old text.", "the text is back");
    assert_eq!(
        view["page"]["meta"]["title"], "Scene 1",
        "the title is back"
    );
    assert_eq!(view["page"]["meta"]["status"], "idea", "the status is back");
    assert_eq!(
        view["page"]["meta"]["tags"],
        json!(["kept"]),
        "tags are not part of a restore"
    );
    let list = ok(&mut ws, "snapshot.list", json!({"id": scene}));
    assert_eq!(
        labels(&list),
        ["Before restoring “first”", "first"],
        "the present is kept"
    );
    assert_eq!(list[0]["words"], 5, "with the replaced text");
}

#[test]
fn freezing_snapshots_every_manuscript_page() {
    let mut ws = fresh();
    let chapter = id_of(&ws, "Chapter 1");
    let extra = create(&mut ws, "scene", "Cut scene", &chapter);
    ok(&mut ws, "page.trash", json!({"id": extra}));
    create(&mut ws, "character", "Iris", &Value::Null);
    let count = ok(&mut ws, "draft.freeze", json!({"label": "Draft 1"}));
    assert_eq!(
        count, 3,
        "book, chapter and scene; not the trash, not the wiki"
    );
    let list = ok(&mut ws, "snapshot.list", json!({"id": chapter}));
    assert_eq!(labels(&list), ["Draft 1"], "each page got the label");
}

#[test]
fn unknown_snapshots_and_pages_are_not_found() {
    let mut ws = fresh();
    let restore = json!({"snapshot": SnapshotId::from_bytes([4; 16])});
    assert_eq!(
        call(&mut ws, "snapshot.restore", restore),
        Err(ApiError::NotFound),
        "no such snapshot"
    );
    let list = json!({"id": PageId::from_bytes([4; 16])});
    assert_eq!(
        call(&mut ws, "snapshot.list", list),
        Err(ApiError::NotFound),
        "no such page"
    );
    let take = json!({"id": PageId::from_bytes([4; 16]), "label": "x"});
    assert_eq!(
        call(&mut ws, "snapshot.take", take),
        Err(ApiError::NotFound),
        "nothing to freeze"
    );
}
