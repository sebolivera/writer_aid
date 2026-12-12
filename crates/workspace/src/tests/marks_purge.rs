//! Purging a page takes its marks along, but never a version sync kept (ADR 0019).

use serde_json::{Value, json};
use wa_domain::{MarkId, MarkRecord};

use super::marks::{mark, queue, scene};
use super::{at, create, fresh, ok, pid, reopened, write};

const TEXT: &str = super::marks::TEXT;

#[test]
fn purging_a_page_deletes_its_marks_and_late_ones_go_too() {
    let mut ws = fresh();
    let scene = scene(&mut ws);
    let other = create(&mut ws, "note", "Kept", &Value::Null);
    write(&mut ws, &other, TEXT);
    let doomed = mark(&mut ws, &scene, "rain", "cut");
    let kept = mark(&mut ws, &other, "rain", "good");
    let early = ws.state.marks[&doomed].clone();
    ok(&mut ws, "page.trash", json!({"id": scene}));
    assert_eq!(queue(&mut ws).len(), 1, "trashed pages' marks are hidden");
    ok(&mut ws, "page.purge", json!({"id": scene}));
    assert!(
        matches!(ws.store().marks[&doomed], MarkRecord::Gone(_)),
        "a marker"
    );
    assert!(
        matches!(ws.store().marks[&kept], MarkRecord::Live(_)),
        "others stay"
    );
    ws.marks().apply(early);
    assert_eq!(ws.marks().sweep(at(1)), Ok(1), "a late copy goes too");
    assert_eq!(ws.marks().sweep(at(2)), Ok(0), "once");
    let mut later = reopened(&ws);
    let rows = queue(&mut later);
    assert_eq!(rows.len(), 1, "only the other page's");
    assert_eq!(rows[0]["page"], json!(pid(&later, "Kept")));
}

#[test]
fn a_marker_that_cannot_be_written_never_stops_a_purge() {
    let mut ws = fresh();
    let scene = scene(&mut ws);
    let stuck = mark(&mut ws, &scene, "rain", "cut");
    let other = mark(&mut ws, &scene, "harbour", "fix");
    ok(&mut ws, "page.trash", json!({"id": scene}));
    ws.store_mut().refuse_marks.insert(stuck);
    ok(&mut ws, "page.purge", json!({"id": scene}));
    assert!(
        matches!(ws.store().marks[&other], MarkRecord::Gone(_)),
        "the others go"
    );
    assert!(
        matches!(ws.store().marks[&stuck], MarkRecord::Live(_)),
        "this one waits"
    );
    assert!(ws.marks().sweep(at(1)).is_err(), "still refused");
    ws.store_mut().refuse_marks.clear();
    assert_eq!(ws.marks().sweep(at(2)), Ok(1), "the sweep writes it later");
}

#[test]
fn a_kept_version_of_a_purged_page_is_never_swept_and_counts_as_a_conflict() {
    let mut ws = fresh();
    let scene = scene(&mut ws);
    let id = mark(&mut ws, &scene, "rain", "fix");
    let MarkRecord::Live(version) = ws.state.marks[&id].clone() else {
        panic!("live");
    };
    ok(&mut ws, "page.trash", json!({"id": scene}));
    ok(&mut ws, "page.purge", json!({"id": scene}));
    let copy = MarkId::from_bytes([7; 16]);
    assert_eq!(
        ws.marks().add_copy(copy, *version),
        Ok(true),
        "an edit made meanwhile"
    );
    assert_eq!(ws.marks().sweep(at(1)), Ok(0), "not swept");
    assert_eq!(ws.marks().open_conflicts(), 1, "in the conflict count");
    let rows = queue(&mut ws);
    assert_eq!(rows.len(), 1, "listed");
    assert_eq!(
        (&rows[0]["page_gone"], &rows[0]["conflict"]),
        (&json!(true), &json!(true))
    );
    ok(&mut ws, "mark.done", json!({"id": copy, "done": true}));
    assert_eq!(ws.marks().open_conflicts(), 0, "done");
    ok(&mut ws, "mark.delete", json!({"id": copy}));
    assert!(queue(&mut ws).is_empty(), "deleted by the writer only");
}

#[test]
fn a_mark_edited_after_its_page_was_purged_is_kept_as_a_conflict() {
    let mut ws = fresh();
    let scene = scene(&mut ws);
    let id = mark(&mut ws, &scene, "rain", "fix");
    let MarkRecord::Live(mut edited) = ws.state.marks[&id].clone() else {
        panic!("live");
    };
    ok(&mut ws, "page.trash", json!({"id": scene}));
    ok(&mut ws, "page.purge", json!({"id": scene}));
    edited.note = "Newer".to_owned();
    edited.updated = at(5);
    ws.marks().apply(MarkRecord::Live(edited));
    assert_eq!(ws.marks().sweep(at(6)), Ok(0), "never swept");
    assert!(
        matches!(&ws.store().marks[&id], MarkRecord::Live(it) if it.conflict),
        "kept as a conflict"
    );
    let rows = queue(&mut ws);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["page_gone"], json!(true));
}
