//! Every stored struct keeps keys it does not know, at every level, and every enum refuses
//! variants it does not know (ADR 0014). Add each new stored type here. The `lineage` stamp
//! of every record is audited the same way in `wa-sync` (`lineage/tests.rs`) and the app
//! (`tests/lineage_bad.rs`, and the fixture `format-2-a`).

#[cfg(test)]
mod tests {
    use serde::Serialize;
    use serde::de::DeserializeOwned;
    use serde_json::{Value, json};
    use wa_domain::{
        DeviceState, MarkRecord, PageRecord, RelationRecord, Snapshot, SnapshotRecord,
    };

    const ID: &str = "00000000000000000000000001";

    fn meta() -> Value {
        let fields = json!({
            "a": {"type": "text", "value": "x"}, "b": {"type": "number", "value": 1},
            "c": {"type": "choice", "value": "x"}, "d": {"type": "link", "value": ID},
            "e": {"type": "links", "value": [ID]}});
        let field = |ty: Value| json!({"key": "k", "label": "L", "ty": ty, "help": "", "later": 1});
        let sheet = [
            json!({"type": "text"}),
            json!({"type": "number"}),
            json!({"type": "choice", "options": ["x"]}),
            json!({"type": "link", "kind": "scene"}),
            json!({"type": "links", "kind": null}),
        ];
        let template = json!({"kind": "poem", "behavior": "note", "icon": "x",
            "fields": sheet.map(field), "later": {"deep": [1]}});
        json!({"kind": "template", "title": "T", "parent": ID, "rank": "V", "status": "draft",
            "synopsis": "S", "tags": ["t"], "aliases": ["a"], "fields": fields,
            "template": template, "created": 1, "updated": 2, "trashed": 3,
            "story_date": {"start": {"day": -3, "time": "dawn", "later": 1},
                "end": {"day": 4, "later": [1]}, "later": 1},
            "calendar": {"months": [{"name": "M", "days": 3, "later": 1}], "weekdays": ["W"],
                "first_year": 5, "year_format": "Y #", "later": {"deep": 1}},
            "later": {"deep": [1]}})
    }

    fn records() -> [Value; 10] {
        [
            json!({"state": "live", "id": ID, "meta": meta(), "body": "B", "later": {"deep": [1]}}),
            json!({"state": "gone", "id": ID, "deleted": 1, "later": 1}),
            json!({"id": ID, "page": ID, "label": "L", "taken": 1, "meta": meta(), "body": "B",
                "later": 1}),
            json!({"device": ID, "name": "N", "days": {"20783": 5}, "later": 1,
                "bridge": {"text": "T", "written": 1, "page": ID, "later": 1},
                "last_open": {"page": ID, "cursor": 1, "at": 1, "later": 1}}),
            json!({"id": ID, "page": ID, "label": "L", "taken": 1, "meta": meta(), "body": "B",
                "later": 1}),
            json!({"state": "gone", "id": ID, "page": ID, "deleted": 1, "later": {"deep": [1]}}),
            json!({"state": "live", "id": ID, "from": ID, "to": ID, "label": "L", "back": "B",
                "note": "N", "start": -3, "end": null, "conflict": true, "created": 1,
                "updated": 2, "later": {"deep": [1]}}),
            json!({"state": "gone", "id": ID, "deleted": 1, "later": {"deep": [1]}}),
            json!({"state": "live", "id": ID, "page": ID, "kind": "check", "note": "N",
                "anchor": {"quote": "Q", "prefix": "P", "suffix": "S", "offset": 3,
                    "later": [1]},
                "created": 1, "updated": 2, "done": 3, "conflict": true, "later": {"deep": [1]}}),
            json!({"state": "gone", "id": ID, "page": ID, "deleted": 1, "later": 1}),
        ]
    }

    fn back<T: DeserializeOwned + Serialize>(record: &Value) -> Option<Value> {
        let read = serde_json::from_value::<T>(record.clone()).ok()?;
        serde_json::to_value(read).ok()
    }

    /// Reads `record` as the type it is and writes it back.
    fn round_trip(kind: usize, record: &Value) -> Option<Value> {
        match kind {
            0 | 1 => back::<PageRecord>(record),
            2 => back::<Snapshot>(record),
            3 => back::<DeviceState>(record),
            4 | 5 => back::<SnapshotRecord>(record),
            6 | 7 => back::<RelationRecord>(record),
            _ => back::<MarkRecord>(record),
        }
    }

    #[test]
    fn unknown_keys_survive_at_every_level_of_every_record() {
        for (kind, record) in records().iter().enumerate() {
            assert_eq!(round_trip(kind, record).as_ref(), Some(record), "{kind}");
        }
    }

    #[test]
    fn unknown_variants_are_refused_wherever_they_are() {
        let changes = [
            ("/state", json!("archived")),
            ("/meta/status", json!("polished")),
            ("/meta/fields/a/type", json!("date")),
            ("/meta/template/behavior", json!("timeline")),
            ("/meta/template/fields/0/ty/type", json!("date")),
        ];
        for (at, to) in changes {
            let mut record = records()[0].clone();
            *record.pointer_mut(at).unwrap() = to;
            assert_eq!(round_trip(0, &record), None, "{at}");
        }
    }

    #[test]
    fn a_snapshot_file_is_live_without_state_and_refuses_unknown_states() {
        let [_, _, _, _, live, gone, ..] = records();
        let read = |record: &Value| serde_json::from_value::<SnapshotRecord>(record.clone());
        assert!(
            matches!(read(&live), Ok(SnapshotRecord::Live(_))),
            "as before"
        );
        assert!(
            matches!(read(&gone), Ok(SnapshotRecord::Gone(_))),
            "a tombstone"
        );
        for state in [json!("live"), json!("archived"), json!(null), json!(1)] {
            let mut odd = live.clone();
            odd["state"] = state.clone();
            assert!(read(&odd).is_err(), "{state}: a newer record");
        }
        let mut short = gone;
        short.as_object_mut().unwrap().remove("page");
        assert!(read(&short).is_err(), "a tombstone names its page");
        let old = serde_json::from_value::<Snapshot>(records()[5].clone());
        assert!(
            old.is_err(),
            "older builds cannot read a tombstone as a snapshot"
        );
    }

    #[test]
    fn a_relationship_file_refuses_unknown_states_and_older_shapes() {
        let [_, _, _, _, _, _, live, gone, _, _] = records();
        let read = |record: &Value| serde_json::from_value::<RelationRecord>(record.clone());
        assert!(matches!(read(&live), Ok(RelationRecord::Live(_))), "live");
        assert!(matches!(read(&gone), Ok(RelationRecord::Gone(_))), "gone");
        for state in [json!("archived"), json!(null), json!(1)] {
            let mut odd = live.clone();
            odd["state"] = state.clone();
            assert!(read(&odd).is_err(), "{state}: a newer record");
        }
        let mut bare = live;
        for key in ["note", "start", "end", "conflict"] {
            bare.as_object_mut().unwrap().remove(key);
        }
        assert!(
            matches!(read(&bare), Ok(RelationRecord::Live(_))),
            "optional keys"
        );
    }

    #[test]
    fn a_mark_refuses_kinds_and_states_it_does_not_know() {
        let mark = records()[8].clone();
        for (at, to) in [("/kind", json!("polish")), ("/state", json!("archived"))] {
            let mut odd = mark.clone();
            *odd.pointer_mut(at).unwrap() = to;
            assert_eq!(round_trip(8, &odd), None, "{at}: a newer record");
        }
        let mut short = mark;
        let fields = short.as_object_mut().unwrap();
        fields.remove("note");
        fields.remove("done");
        let read = serde_json::from_value::<MarkRecord>(short).unwrap();
        let MarkRecord::Live(read) = read else {
            panic!("a live mark");
        };
        assert!(read.note.is_empty() && read.done.is_none(), "optional keys");
    }
}
