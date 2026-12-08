//! Relationships between pages (ADR 0018): saved, listed both ways, removed by marker, and
//! removed with a purged page.

use serde_json::{Value, json};
use wa_api::ApiError;
use wa_domain::{Extra, Relation, RelationId, RelationRecord};

use super::{NOW, Ws, at, call, create, fresh, ok, reopened};

/// Iris and Maren, two characters, and a relationship "Iris — sister of — Maren".
fn sisters() -> (Ws, Value, Value, RelationId) {
    let mut ws = fresh();
    let iris = create(&mut ws, "character", "Iris", &Value::Null);
    let maren = create(&mut ws, "character", "Maren", &Value::Null);
    let id = save(
        &mut ws,
        &json!(null),
        &json!(null),
        &draft(&iris, &maren, "sister of"),
    );
    (ws, iris, maren, id)
}

fn draft(from: &Value, to: &Value, label: &str) -> Value {
    json!({"from": from, "to": to, "label": label, "back": "sister of", "note": "",
        "start": 1200, "end": null})
}

fn save(ws: &mut Ws, id: &Value, base: &Value, draft: &Value) -> RelationId {
    let args = json!({"id": id, "base": base, "draft": draft});
    serde_json::from_value(ok(ws, "relation.save", args)).unwrap()
}

fn listed(ws: &mut Ws, page: &Value) -> Vec<(String, String)> {
    let rows = ok(ws, "relation.list", json!({"page": page}));
    let rows = rows.as_array().unwrap().iter();
    rows.map(|row| {
        (
            row["title"].as_str().unwrap().to_owned(),
            row["role"].as_str().unwrap().to_owned(),
        )
    })
    .collect()
}

fn purge(ws: &mut Ws, page: &Value) {
    ok(ws, "page.trash", json!({"id": page}));
    ok(ws, "page.purge", json!({"id": page}));
}

#[test]
fn a_relationship_shows_on_both_pages_and_survives_an_unlock() {
    let (mut ws, iris, maren, _id) = sisters();
    let pair = |title: &str| vec![(title.to_owned(), "sister of".to_owned())];
    assert_eq!(
        listed(&mut ws, &maren),
        pair("Iris"),
        "Maren's page: Iris — sister of"
    );
    assert_eq!(
        listed(&mut ws, &iris),
        pair("Maren"),
        "Iris's page: Maren — sister of"
    );
    let mut again = reopened(&ws);
    assert_eq!(listed(&mut again, &maren), pair("Iris"), "after an unlock");
    let groups = ok(&mut again, "relation.all", json!(null));
    let titles: Vec<&str> = groups
        .as_array()
        .unwrap()
        .iter()
        .map(|g| g["title"].as_str().unwrap())
        .collect();
    assert_eq!(titles, ["Iris", "Maren"], "one group per character");
    assert_eq!(
        groups[0]["rows"][0]["draft"]["start"], 1200,
        "story days kept as they are"
    );
}

#[test]
fn an_edit_needs_the_version_the_writer_saw() {
    let (mut ws, iris, maren, id) = sisters();
    let seen = draft(&iris, &maren, "sister of");
    let changed = draft(&iris, &maren, "half-sister of");
    save(&mut ws, &json!(id), &seen, &changed);
    let args = json!({"id": id, "base": seen, "draft": draft(&iris, &maren, "cousin of")});
    let stale = call(&mut ws, "relation.save", args);
    assert!(matches!(stale, Err(ApiError::Invalid(_))), "{stale:?}");
    assert_eq!(
        ws.store().relations[&id].label,
        "half-sister of",
        "nothing lost"
    );
}

#[test]
fn bad_drafts_are_refused() {
    let (mut ws, iris, maren, _id) = sisters();
    let to_self = draft(&iris, &iris, "sister of");
    let mut blank = draft(&iris, &maren, " ");
    let missing = json!({"from": iris, "to": null, "label": "a", "back": "b", "note": ""});
    for bad in [to_self, blank.clone(), missing] {
        let args = json!({"id": null, "base": null, "draft": bad});
        assert!(call(&mut ws, "relation.save", args).is_err(), "{bad}");
    }
    ok(&mut ws, "page.trash", json!({"id": maren}));
    blank["label"] = json!("friend of");
    let args = json!({"id": null, "base": null, "draft": blank});
    assert!(
        call(&mut ws, "relation.save", args).is_err(),
        "a page in the trash"
    );
    assert!(
        listed(&mut ws, &iris).is_empty(),
        "hidden while Maren is in the trash"
    );
    ok(&mut ws, "page.restore", json!({"id": maren}));
    assert_eq!(listed(&mut ws, &iris).len(), 1, "back with her");
}

#[test]
fn removing_leaves_a_marker() {
    let (mut ws, iris, _maren, id) = sisters();
    ok(&mut ws, "relation.remove", json!({"id": id}));
    assert!(listed(&mut ws, &iris).is_empty(), "gone");
    assert!(
        ws.store().relation_tombstones.contains_key(&id),
        "a marker, not a deletion"
    );
    assert!(
        call(&mut ws, "relation.remove", json!({"id": id})).is_err(),
        "only once"
    );
}

#[test]
fn purging_a_page_removes_its_relationships_and_late_ones_are_swept() {
    let (mut ws, iris, maren, id) = sisters();
    let other = create(&mut ws, "character", "Corvin", &Value::Null);
    let kept = save(
        &mut ws,
        &json!(null),
        &json!(null),
        &draft(&other, &iris, "friend of"),
    );
    purge(&mut ws, &maren);
    let store = ws.store();
    assert_eq!(
        store.relation_tombstones[&id].deleted, NOW,
        "marker of the purge"
    );
    assert!(store.relations.contains_key(&kept), "others stay");
    let late = Relation {
        id: RelationId::from_bytes([9; 16]),
        from: serde_json::from_value(maren.clone()).unwrap(),
        to: serde_json::from_value(other).unwrap(),
        label: "a".to_owned(),
        back: "b".to_owned(),
        note: String::new(),
        start: None,
        end: None,
        conflict: false,
        created: NOW,
        updated: NOW,
        extra: Extra::new(),
    };
    ws.relations()
        .apply(RelationRecord::Live(Box::new(late.clone())));
    assert_eq!(
        ws.relations().sweep(at(1)),
        Ok(1),
        "one arrived after the purge"
    );
    assert_eq!(ws.relations().sweep(at(2)), Ok(0), "once");
    assert!(
        ws.store().relation_tombstones.contains_key(&late.id),
        "marker"
    );
}

#[test]
fn a_kept_version_becomes_a_flagged_copy_once() {
    let (mut ws, iris, _maren, id) = sisters();
    let version = ws.relations().get(id).unwrap().clone();
    let copy = RelationId::from_bytes([3; 16]);
    assert_eq!(
        ws.relations().add_copy(copy, version.clone(), at(1)),
        Ok(true)
    );
    assert_eq!(
        ws.relations().add_copy(copy, version, at(2)),
        Ok(false),
        "once"
    );
    assert!(ws.store().relations[&copy].conflict, "flagged");
    let rows = ok(&mut ws, "relation.list", json!({"page": iris}));
    assert_eq!(rows.as_array().unwrap().len(), 2, "both shown");
}
