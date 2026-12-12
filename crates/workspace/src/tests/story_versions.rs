//! The calendar in use never changes on its own: imports, restores and choices.

use serde_json::{Value, json};

use super::{fresh, ok};
use crate::tests::Ws;

fn months(first_year: i64) -> Value {
    json!({"months": [{"name": "Thaw", "days": 30}], "first_year": first_year})
}

fn in_use(ws: &mut Ws) -> Value {
    ok(ws, "calendar.get", json!(null))
}

#[test]
fn an_imported_calendar_is_another_version_never_the_one_in_use() {
    let mut old = fresh();
    ok(&mut old, "calendar.set", json!({"calendar": months(1)}));
    let files = ok(
        &mut old,
        "export.backup",
        json!({"scope": {"type": "vault"}}),
    )["files"]
        .clone();
    for _ in 0..8 {
        let mut ws = fresh();
        ok(&mut ws, "calendar.set", json!({"calendar": months(500)}));
        ok(
            &mut ws,
            "import.files",
            json!({"files": files, "parent": null}),
        );
        let view = in_use(&mut ws);
        assert_eq!(
            view["calendar"]["first_year"], 500,
            "kept, whatever the ids"
        );
        assert_eq!(view["others"][0]["calendar"]["first_year"], 1, "offered");
    }
}

#[test]
fn a_restored_calendar_never_displaces_the_one_in_use() {
    for _ in 0..8 {
        let mut ws = fresh();
        ok(&mut ws, "calendar.set", json!({"calendar": months(1)}));
        let old = in_use(&mut ws)["page"].clone();
        ok(&mut ws, "page.trash", json!({"id": old}));
        ok(&mut ws, "calendar.set", json!({"calendar": months(500)}));
        ok(&mut ws, "page.restore", json!({"id": old}));
        let view = in_use(&mut ws);
        assert_eq!(
            view["calendar"]["first_year"], 500,
            "the newer one stays in use"
        );
        assert_eq!(
            view["others"][0]["page"], old,
            "the restored one is offered"
        );
    }
}

#[test]
fn using_another_version_keeps_the_one_it_replaces() {
    let mut ws = fresh();
    ok(&mut ws, "calendar.set", json!({"calendar": months(1)}));
    let current = in_use(&mut ws);
    let stale = json!({"calendar": months(500), "base": months(7)});
    let view = ok(&mut ws, "calendar.set", stale);
    let other = view["others"][0]["page"].clone();
    let swapped = ok(&mut ws, "calendar.use", json!({"page": other}));
    assert_eq!(swapped["page"], current["page"], "same page in use");
    assert_eq!(swapped["calendar"]["first_year"], 1, "the chosen version");
    assert_eq!(
        swapped["others"][0]["calendar"]["first_year"], 500,
        "the replaced one kept"
    );
}

#[test]
fn copies_alone_are_offered_never_promoted() {
    let mut ws = fresh();
    ok(&mut ws, "calendar.set", json!({"calendar": months(1)}));
    let stale = json!({"calendar": months(500), "base": months(7)});
    let view = ok(&mut ws, "calendar.set", stale);
    let used = view["page"].clone();
    ok(&mut ws, "page.trash", json!({"id": used}));
    let left = in_use(&mut ws);
    assert_eq!(left["page"], Value::Null, "no calendar in use");
    assert_eq!(
        left["calendar"]["months"],
        json!([]),
        "plain days meanwhile"
    );
    let copy = left["others"][0]["page"].clone();
    let chosen = ok(&mut ws, "calendar.use", json!({"page": copy}));
    assert_eq!(chosen["page"], copy, "in use once chosen");
    assert_eq!(chosen["others"], json!([]));
}
