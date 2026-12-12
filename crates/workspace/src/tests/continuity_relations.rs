//! `continuity.list`: relationships with themselves, or with an end in the trash or gone.

use serde_json::{Value, json};
use wa_domain::{Extra, PageId, Relation, RelationId};

use super::continuity::{findings, of, pair};
use super::{NOW, Ws, create, fresh, ok};

/// Puts relationship `n` (labels "label n", "back n") in memory, as sync would.
fn relate(ws: &mut Ws, n: u8, from: PageId, to: PageId) {
    let relation = Relation {
        id: RelationId::from_bytes([n; 16]),
        from,
        to,
        label: format!("label {n}"),
        back: format!("back {n}"),
        note: String::new(),
        start: None,
        end: None,
        conflict: false,
        created: NOW,
        updated: NOW,
        extra: Extra::new(),
    };
    ws.state.relations.insert(relation.id, relation);
}

#[test]
fn relationships_with_themselves_or_the_trash_are_found() {
    let mut ws = fresh();
    let iris = create(&mut ws, "character", "Iris", &Value::Null);
    let maren = create(&mut ws, "character", "Maren", &Value::Null);
    let cut = create(&mut ws, "character", "Cut", &Value::Null);
    let id = |value: &Value| serde_json::from_value::<PageId>(value.clone()).unwrap();
    for (n, from, to) in [
        (1, &iris, &maren),
        (2, &iris, &iris),
        (3, &maren, &cut),
        (4, &cut, &cut),
    ] {
        relate(&mut ws, n, id(from), id(to));
    }
    assert_eq!(
        of(&mut ws, "relationship"),
        vec![pair("Cut", ""), pair("Iris", "")],
        "the self ones"
    );
    ok(&mut ws, "page.trash", json!({"id": cut}));
    relate(&mut ws, 5, id(&iris), PageId::from_bytes([9; 16]));
    let found = findings(&mut ws);
    let rows: Vec<(&str, &str, &str)> = found
        .iter()
        .map(|it| {
            (
                it["page"]["title"].as_str().unwrap(),
                it["why"].as_str().unwrap(),
                it["name"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        rows,
        vec![
            ("Iris", "same_page", "label 2"),
            ("Iris", "no_page", "label 5"),
            ("Maren", "trashed", "label 3")
        ],
        "both ends in the trash: nothing to open"
    );
}
