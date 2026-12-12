//! Reading marks: they never touch the text, re-attach after edits, detach when their
//! passage goes, and go with a purged page (ADR 0019).

use serde_json::{Value, json};
use wa_domain::{MarkId, MarkRecord};

use super::{NOW, Ws, call, create, fresh, id_of, ok, reopened, write};

pub(super) const TEXT: &str = "The rain fell on the harbour. Nobody came. The rain stopped.";

/// Marks `quote` (its first occurrence) on `page`.
pub(super) fn mark(ws: &mut Ws, page: &Value, quote: &str, kind: &str) -> MarkId {
    let id: wa_domain::PageId = serde_json::from_value(page.clone()).unwrap();
    let from = ws.state.pages[&id].body.find(quote).unwrap();
    let args = json!({"page": page, "from": from, "to": from + quote.len(),
        "kind": kind, "note": " A synthetic note. "});
    serde_json::from_value(ok(ws, "mark.add", args)).unwrap()
}

pub(super) fn queue(ws: &mut Ws) -> Vec<Value> {
    let list = ok(ws, "mark.list", Value::Null);
    list.as_array().unwrap().clone()
}

pub(super) fn scene(ws: &mut Ws) -> Value {
    let scene = id_of(ws, "Scene 1");
    write(ws, &scene, TEXT);
    scene
}

#[test]
fn a_mark_keeps_the_text_and_follows_its_passage() {
    let mut ws = fresh();
    let scene = scene(&mut ws);
    let id = mark(&mut ws, &scene, "Nobody came.", "fix");
    let page = ok(&mut ws, "page.get", json!({"id": scene}));
    assert_eq!(page["page"]["body"], TEXT, "the text is never changed");
    let row = &queue(&mut ws)[0];
    assert_eq!(row["at"], 30, "where it is");
    assert_eq!(
        (&row["note"], &row["chapter_title"]),
        (&json!("A synthetic note."), &json!("Chapter 1"))
    );
    write(&mut ws, &scene, &format!("A new first line.\n{TEXT}"));
    assert_eq!(queue(&mut ws)[0]["at"], 48, "moved with the edit");
    let spans = ok(&mut ws, "mark.page", json!({"id": scene}));
    assert_eq!(
        (&spans[0]["from"], &spans[0]["to"]),
        (&json!(48), &json!(60))
    );
    write(&mut ws, &scene, "The rain fell. The rain stopped.");
    let detached = &queue(&mut ws)[0];
    assert_eq!(
        (&detached["at"], &detached["quote"]),
        (&Value::Null, &json!("Nobody came.")),
        "detached, listed"
    );
    assert_eq!(
        ok(&mut ws, "mark.page", json!({"id": scene})),
        json!([]),
        "not drawn"
    );
    assert!(
        matches!(ws.state.marks[&id], MarkRecord::Live(_)),
        "never dropped"
    );
}

#[test]
fn marks_are_edited_done_and_deleted_by_marker() {
    let mut ws = fresh();
    let scene = scene(&mut ws);
    let id = mark(&mut ws, &scene, "harbour", "check");
    ok(
        &mut ws,
        "mark.edit",
        json!({"id": id, "kind": "idea", "note": "Other"}),
    );
    ok(&mut ws, "mark.done", json!({"id": id, "done": true}));
    let writes = ws.store().writes;
    ok(&mut ws, "mark.done", json!({"id": id, "done": true}));
    assert_eq!(
        ws.store().writes,
        writes,
        "nothing changed, nothing written"
    );
    let row = &queue(&mut ws)[0];
    assert_eq!((&row["kind"], &row["done"]), (&json!("idea"), &json!(NOW)));
    assert_eq!(
        ok(&mut ws, "mark.page", json!({"id": scene})),
        json!([]),
        "done is hidden"
    );
    ok(&mut ws, "mark.delete", json!({"id": id}));
    assert!(queue(&mut ws).is_empty(), "gone from the queue");
    assert!(
        matches!(ws.store().marks[&id], MarkRecord::Gone(_)),
        "a marker, not a missing file"
    );
    let again = call(
        &mut ws,
        "mark.edit",
        json!({"id": id, "kind": "fix", "note": ""}),
    );
    assert_eq!(
        again,
        Err(wa_api::ApiError::NotFound),
        "a deleted mark stays deleted"
    );
    let mut later = reopened(&ws);
    assert!(queue(&mut later).is_empty(), "after an unlock too");
}

#[test]
fn bad_ranges_are_refused() {
    let mut ws = fresh();
    let scene = scene(&mut ws);
    for (from, to) in [(3, 3), (5, 2), (0, 999)] {
        let args = json!({"page": scene, "from": from, "to": to, "kind": "fix", "note": ""});
        assert!(call(&mut ws, "mark.add", args).is_err(), "{from}..{to}");
    }
    assert!(ws.store().marks.is_empty(), "nothing written");
}

#[test]
fn reading_follows_the_binder_and_skips_the_trash() {
    let mut ws = fresh();
    let chapter = id_of(&ws, "Chapter 1");
    let scene = scene(&mut ws);
    let second = create(&mut ws, "scene", "Scene 2", &chapter);
    let gone = create(&mut ws, "scene", "Scene 3", &chapter);
    ok(&mut ws, "page.trash", json!({"id": gone}));
    mark(&mut ws, &scene, "Nobody", "fix");
    let read = ok(&mut ws, "read.pages", json!({"root": chapter}));
    let titles: Vec<&str> = read
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["title"].as_str().unwrap())
        .collect();
    assert_eq!(
        titles,
        ["Chapter 1", "Scene 1", "Scene 2"],
        "binder order, no trash"
    );
    assert_eq!(read[1]["marks"][0]["from"], 30, "marks to highlight");
    let all = ok(&mut ws, "read.pages", json!({"root": null}));
    assert_eq!(all.as_array().unwrap().len(), 4, "the book too");
    let one = ok(&mut ws, "read.pages", json!({"root": second}));
    assert_eq!(one.as_array().unwrap().len(), 1, "a scene alone");
    let trashed = call(&mut ws, "read.pages", json!({"root": gone}));
    assert!(trashed.is_err(), "not from the trash");
}

#[test]
fn a_kept_version_becomes_another_mark_once() {
    let mut ws = fresh();
    let scene = scene(&mut ws);
    let id = mark(&mut ws, &scene, "rain", "fix");
    let MarkRecord::Live(version) = ws.state.marks[&id].clone() else {
        panic!("live");
    };
    let copy = MarkId::from_bytes([9; 16]);
    assert_eq!(
        ws.marks().add_copy(copy, (*version).clone()),
        Ok(true),
        "made"
    );
    assert_eq!(ws.marks().add_copy(copy, *version), Ok(false), "once");
    assert_eq!(queue(&mut ws).len(), 2, "both listed");
}
