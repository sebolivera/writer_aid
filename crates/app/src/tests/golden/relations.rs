//! The relationships a fixture holds (ADR 0018, from `format-2-d`): a live one with every
//! key and some it does not know, a removed one, and a conflict copy of the first.

use std::sync::Arc;

use serde_json::{Value, json};
use wa_domain::{Id, Relation, RelationId, RelationRecord, RelationTombstone};
use wa_sync::lineage::Lineage;
use wa_vault::{ObjectKind, Vault};
use wa_workspace::Store as _;

use super::cases::id;
use crate::load::Object;
use crate::store::VaultStore;

fn relation(number: u8) -> Value {
    json!({"state": "live", "id": id(number), "from": id(1), "to": id(2),
        "label": "sister of", "back": "sister of", "note": "Synthetic: é — “quotes”.",
        "start": 1200, "end": null, "conflict": false, "created": 9,
        "updated": 10, "later": {"deep": [1, {"deeper": 0.5}]}})
}

fn live(record: Value) -> Relation {
    match serde_json::from_value(record).unwrap() {
        RelationRecord::Live(relation) => *relation,
        RelationRecord::Gone(_) => panic!("not a live relationship"),
    }
}

/// Relationship 19, relationship 20 then its marker, and a conflict copy of 19 under the
/// id every device would give it.
pub(super) fn fill(vault: &Arc<Vault>, store: &mut VaultStore) {
    store.put_relation(&live(relation(19))).unwrap();
    let mut other = relation(20);
    other["label"] = json!("mentor of");
    other["back"] = json!("student of");
    store.put_relation(&live(other)).unwrap();
    let gone = json!({"id": id(20), "deleted": 11, "later": 12});
    let gone: RelationTombstone = serde_json::from_value(gone).unwrap();
    store.put_relation_tombstone(&gone).unwrap();
    let raw: Id<()> = id(19).parse().unwrap();
    let plain = vault.read(ObjectKind::Relation, &raw).unwrap().unwrap();
    let lineage = Lineage::of(&serde_json::from_slice(&plain).unwrap());
    let object = Object {
        kind: ObjectKind::Relation,
        id: *raw.as_bytes(),
    };
    let copy: RelationId = object.copy_id(&lineage, 0).unwrap();
    let mut kept = live(relation(19));
    kept.id = copy;
    kept.conflict = true;
    store.put_relation(&kept).unwrap();
}
