//! Sync hooks, unknown calls, store failures, persistence and redacted debug output.

use serde_json::{Value, json};
use wa_api::ApiError;
use wa_domain::{PageId, PageRecord, Snapshot, SnapshotId, Tombstone};

use super::{NOW, at, call, create, fresh, id_of, ok, pid, reopened, titles, write};
use crate::{Loaded, MemoryStore, StoreError};

#[test]
fn calls_for_the_app_are_unknown_here() {
    let mut ws = fresh();
    for name in [
        "session.status",
        "sync.now",
        "settings.get",
        "export.to_folder",
        "import.from_folder",
        "nope",
    ] {
        let answer = call(&mut ws, name, Value::Null);
        assert_eq!(
            answer,
            Err(ApiError::UnknownCall(name.to_owned())),
            "{name} is the app's"
        );
    }
    let bad = call(&mut ws, "page.get", json!({"id": 5}));
    assert!(
        matches!(bad, Err(ApiError::Invalid(_))),
        "malformed arguments are invalid"
    );
}

#[test]
fn a_new_vault_writes_one_file_per_page() {
    let ws = fresh();
    assert_eq!(
        ws.store().writes,
        12,
        "nine templates, a book, a chapter, a scene"
    );
    assert_eq!(ws.store().pages.len(), 12, "all of them in the store");
}

#[test]
fn conflict_copies_sit_right_after_the_original() {
    let mut ws = fresh();
    let chapter = id_of(&ws, "Chapter 1");
    create(&mut ws, "scene", "Scene 2", &chapter);
    let mut theirs = ws.state.pages[&pid(&ws, "Scene 1")].clone();
    theirs.body = "Their version.".to_owned();
    let copy = PageId::from_bytes([9; 16]);
    let added = ws.add_conflict_copy(copy, theirs.clone(), at(1)).unwrap();
    assert!(added, "a new copy");
    let again = ws.add_conflict_copy(copy, theirs.clone(), at(2)).unwrap();
    assert!(!again, "never twice");
    let tree = ok(&mut ws, "binder.tree", Value::Null);
    let scenes = titles(&tree[0]["children"][0]["children"], "page");
    assert_eq!(
        scenes,
        ["Scene 1", "Scene 1 (conflict copy)", "Scene 2"],
        "next to the original"
    );
    let stored = &ws.store().pages[&copy];
    assert_eq!(stored.meta.tags, ["conflict"], "tagged for review");
    assert_eq!(stored.body, "Their version.", "their text is kept");
    ws.bury(copy, at(3)).unwrap();
    let purged = ws.add_conflict_copy(copy, theirs, at(4)).unwrap();
    assert!(!purged, "nor after it was purged");
}

#[test]
fn applied_changes_update_memory_without_writing() {
    let mut ws = fresh();
    let scene = pid(&ws, "Scene 1");
    let writes = ws.store().writes;
    let mut theirs = ws.state.pages[&scene].clone();
    theirs.meta.title = "Arrival".to_owned();
    ws.apply_page(PageRecord::Live(Box::new(theirs.clone())));
    let hits = ok(
        &mut ws,
        "search.titles",
        json!({"query": "arrival", "limit": 3}),
    );
    assert_eq!(hits[0]["page"]["title"], "Arrival", "the index follows");
    let snapshot = Snapshot {
        id: SnapshotId::from_bytes([2; 16]),
        page: scene,
        label: "from the phone".to_owned(),
        taken: NOW,
        meta: theirs.meta,
        body: theirs.body,
        extra: wa_domain::Extra::new(),
    };
    ws.apply_snapshot(wa_domain::SnapshotRecord::Live(Box::new(snapshot)));
    let list = ok(&mut ws, "snapshot.list", json!({"id": scene}));
    assert_eq!(list[0]["label"], "from the phone", "snapshots too");
    ws.apply_page(PageRecord::Gone(Box::new(Tombstone {
        id: scene,
        deleted: NOW,
        extra: wa_domain::Extra::new(),
    })));
    assert_eq!(
        call(&mut ws, "page.get", json!({"id": scene})),
        Err(ApiError::NotFound),
        "deleted"
    );
    assert_eq!(ws.store().writes, writes, "sync already stored all of it");
}

#[test]
fn a_failing_store_leaves_memory_unchanged() {
    let mut ws = fresh();
    let scene = id_of(&ws, "Scene 1");
    ws.store_mut().refuse = true;
    let failed = call(
        &mut ws,
        "page.save_text",
        json!({"id": scene, "body": "lost?"}),
    );
    assert!(
        matches!(failed, Err(ApiError::Storage(_))),
        "the error reaches the UI"
    );
    let view = ok(&mut ws, "page.get", json!({"id": scene}));
    assert_eq!(view["page"]["body"], "", "memory still matches the disk");
    assert_eq!(
        ApiError::from(StoreError::Locked),
        ApiError::Locked,
        "locked maps to locked"
    );
}

#[test]
fn reopening_the_store_gives_the_same_answers() {
    let mut ws = fresh();
    let scene = id_of(&ws, "Scene 1");
    write(&mut ws, &scene, "Words that [[Scene 1]] keeps.");
    ok(&mut ws, "inbox.capture", json!({"text": "an idea"}));
    ok(
        &mut ws,
        "snapshot.take",
        json!({"id": scene, "label": "kept"}),
    );
    ok(
        &mut ws,
        "bridge.set",
        json!({"text": "next", "page": scene}),
    );
    let book = id_of(&ws, "My Book");
    ok(&mut ws, "page.trash", json!({"id": book}));
    ok(&mut ws, "page.restore", json!({"id": book}));
    let mut again = reopened(&ws);
    for name in [
        "binder.tree",
        "wiki.list",
        "pages.titles",
        "inbox.list",
        "bridge.get",
    ] {
        assert_eq!(
            ok(&mut again, name, Value::Null),
            ok(&mut ws, name, Value::Null),
            "{name}"
        );
    }
    let view = json!({"id": scene});
    assert_eq!(
        ok(&mut again, "page.get", view.clone()),
        ok(&mut ws, "page.get", view),
        "page.get"
    );
}

#[test]
fn debug_output_never_shows_writing() {
    let ws = fresh();
    let shown = format!("{ws:?} {:?} {:?}", ws.store(), ws.store().loaded());
    assert!(
        !shown.contains("My Book") && !shown.contains("Scene"),
        "no titles: {shown}"
    );
    assert!(shown.contains("pages: 12"), "counts only: {shown}");
    let empty = format!("{:?}", Loaded::default());
    assert_eq!(
        empty,
        "Loaded { pages: 0, tombstones: 0, snapshots: 0, devices: 0, marks: 0, relations: 0 }",
        "counts"
    );
    assert_eq!(
        format!("{:?}", MemoryStore::default())
            .matches(": 0")
            .count(),
        12,
        "all empty"
    );
}
