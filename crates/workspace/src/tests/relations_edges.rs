//! Relationships at the edges (ADR 0018): flagged copies outlive a purge, refused markers
//! wait for the sweep, and ends that are missing, trashed or conflict copies.

use serde_json::{Value, json};
use wa_api::ApiError;
use wa_domain::{Extra, Page, PageId, Relation, RelationId, RelationRecord};

use super::{NOW, Ws, at, call, create, fresh, ok};

fn page_id(value: &Value) -> PageId {
    serde_json::from_value(value.clone()).unwrap()
}

/// "`from` — sister of — `to`", as sync would bring it in.
fn arrived(ws: &mut Ws, byte: u8, (from, to): (PageId, PageId), conflict: bool) -> RelationId {
    let relation = Relation {
        id: RelationId::from_bytes([byte; 16]),
        from,
        to,
        label: "sister of".to_owned(),
        back: "sister of".to_owned(),
        note: String::new(),
        start: None,
        end: None,
        conflict,
        created: NOW,
        updated: NOW,
        extra: Extra::new(),
    };
    ws.relations()
        .apply(RelationRecord::Live(Box::new(relation)));
    RelationId::from_bytes([byte; 16])
}

fn purge(ws: &mut Ws, page: &Value) {
    ok(ws, "page.trash", json!({"id": page}));
    ok(ws, "page.purge", json!({"id": page}));
}

fn titles(ws: &mut Ws, page: &Value) -> Vec<String> {
    let rows = ok(ws, "relation.list", json!({"page": page}));
    let rows = rows.as_array().unwrap().iter();
    rows.map(|row| row["title"].as_str().unwrap().to_owned())
        .collect()
}

fn two() -> (Ws, Value, Value) {
    let mut ws = fresh();
    let iris = create(&mut ws, "character", "Iris", &Value::Null);
    let maren = create(&mut ws, "character", "Maren", &Value::Null);
    (ws, iris, maren)
}

#[test]
fn a_flagged_copy_outlives_the_purge_of_its_page_and_stays_visible() {
    let (mut ws, iris, maren) = two();
    let ends = (page_id(&iris), page_id(&maren));
    let plain = arrived(&mut ws, 1, ends, false);
    let copy = arrived(&mut ws, 2, ends, true);
    purge(&mut ws, &maren);
    assert_eq!(ws.relations().sweep(at(1)), Ok(0), "nothing left to mark");
    let store = ws.store();
    assert!(
        store.relation_tombstones.contains_key(&plain),
        "the plain one goes"
    );
    assert!(
        !store.relation_tombstones.contains_key(&copy),
        "the edit made meanwhile stays"
    );
    assert_eq!(
        titles(&mut ws, &iris),
        [""],
        "shown, its other page missing"
    );
    assert_eq!(ws.relations().flagged(), 1, "an open conflict");
    let base = ok(&mut ws, "relation.list", json!({"page": iris}))[0]["draft"].clone();
    let mut draft = base.clone();
    draft["label"] = json!("twin of");
    let args = json!({"id": copy, "base": base, "draft": draft});
    assert!(
        call(&mut ws, "relation.save", args).is_ok(),
        "relabelled though Maren is gone"
    );
    assert_eq!(ws.relations().flagged(), 0, "an edit settles it");
}

#[test]
fn a_refused_marker_never_aborts_the_purge_and_the_sweep_retries_it() {
    let (mut ws, iris, maren) = two();
    let id = arrived(&mut ws, 1, (page_id(&iris), page_id(&maren)), false);
    ws.store_mut().refuse_relations.insert(id);
    purge(&mut ws, &maren);
    assert!(
        ws.store().tombstones.contains_key(&page_id(&maren)),
        "purged all the same"
    );
    assert!(ws.relations().get(id).is_some(), "the marker waits");
    assert!(ws.relations().sweep(at(1)).is_err(), "still refused");
    ws.store_mut().refuse_relations.clear();
    assert_eq!(ws.relations().sweep(at(2)), Ok(1), "written by the sweep");
    assert!(ws.store().relation_tombstones.contains_key(&id));
}

#[test]
fn a_missing_or_not_yet_synced_end_is_shown_and_never_swept() {
    let (mut ws, iris, _maren) = two();
    let elsewhere = PageId::from_bytes([7; 16]);
    arrived(&mut ws, 1, (page_id(&iris), elsewhere), false);
    assert_eq!(titles(&mut ws, &iris), [""], "a missing page");
    assert_eq!(
        ws.relations().sweep(at(1)),
        Ok(0),
        "not purged, only missing"
    );
    let groups = ok(&mut ws, "relation.all", Value::Null);
    assert_eq!(groups.as_array().unwrap().len(), 1, "only Iris is here");
}

#[test]
fn a_trashed_end_hides_it_without_marking_it_and_a_new_end_must_be_live() {
    let (mut ws, iris, maren) = two();
    let id = arrived(&mut ws, 1, (page_id(&iris), page_id(&maren)), false);
    ok(&mut ws, "page.trash", json!({"id": maren}));
    assert!(titles(&mut ws, &iris).is_empty(), "hidden");
    assert_eq!(ws.relations().sweep(at(1)), Ok(0), "trash is not a purge");
    let corvin = create(&mut ws, "character", "Corvin", &Value::Null);
    let base = json!({"from": iris, "to": maren, "label": "sister of",
        "back": "sister of", "note": "", "start": null, "end": null});
    let mut moved = base.clone();
    moved["to"] = corvin;
    ok(&mut ws, "page.trash", json!({"id": moved["to"]}));
    let args = json!({"id": id, "base": base, "draft": moved});
    let refused = call(&mut ws, "relation.save", args);
    assert!(
        matches!(&refused, Err(ApiError::Invalid(why)) if why.contains("not in the trash")),
        "{refused:?}"
    );
}

#[test]
fn a_conflict_copy_page_can_be_related_like_any_page() {
    let (mut ws, iris, maren) = two();
    let view = ok(&mut ws, "page.get", json!({"id": maren}));
    let version: Page = serde_json::from_value(view["page"].clone()).unwrap();
    let copy = PageId::from_bytes([5; 16]);
    assert_eq!(ws.add_conflict_copy(copy, version, at(1)), Ok(true));
    arrived(&mut ws, 1, (page_id(&iris), copy), false);
    let shown = titles(&mut ws, &iris);
    assert!(shown[0].contains("Maren"), "{shown:?}");
}
