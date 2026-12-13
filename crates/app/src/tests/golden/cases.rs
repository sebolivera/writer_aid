//! What a fixture holds: one record of every kind, value and shape this version stores.
//! All text is made up; every passphrase and word list is for tests only.

use std::sync::Arc;

use serde_json::{Value, json};
use wa_domain::{DeviceState, Id, MarkRecord, Page, PageRecord, Snapshot, SnapshotTombstone};
use wa_sync::lineage::Lineage;
use wa_vault::{ObjectKind, Vault};
use wa_workspace::Store as _;

use crate::load::Object;
use crate::store::VaultStore;

/// The id of synthetic record `number`.
pub(super) fn id(number: u8) -> String {
    let mut bytes = [0; 16];
    bytes[15] = number;
    Id::<()>::from_bytes(bytes).to_string()
}

fn meta(kind: &str, status: Option<&str>) -> Value {
    json!({"kind": kind, "title": "A synthetic page", "parent": null, "rank": "V",
        "status": status, "synopsis": "Made up.", "tags": ["test"], "aliases": ["Other"],
        "fields": {}, "template": null, "created": 1, "updated": 2, "trashed": null,
        "later": {"deep": [1, {"deeper": true}]}})
}

fn page(number: u8, meta: &Value) -> Value {
    json!({"state": "live", "id": id(number), "meta": meta,
        "body": format!("Synthetic text {number}: é — “quotes” [[@{}]] TK", id(1)),
        "later": {"deep": [2]}})
}

/// One page for each status, value and field type, a trashed page, a tombstone, a page
/// over 4 KiB and numbers that are no integers where the format allows them.
fn pages() -> Vec<Value> {
    let statuses = [
        Some("idea"),
        Some("draft"),
        Some("revised"),
        Some("final"),
        None,
    ];
    let mut all: Vec<Value> = (1..)
        .zip(statuses)
        .map(|(number, status)| page(number, &meta("scene", status)))
        .collect();
    let mut sheet = meta("poem", None);
    sheet["parent"] = json!(id(1));
    sheet["trashed"] = json!(3);
    sheet["fields"] = json!({
        "text": {"type": "text", "value": "x"}, "number": {"type": "number", "value": -5},
        "choice": {"type": "choice", "value": "x"}, "link": {"type": "link", "value": id(1)},
        "links": {"type": "links", "value": [id(1), id(2)]},
        "edge": {"type": "number", "value": i64::MIN}});
    all.push(page(6, &sheet));
    let field = |key: &str, ty: Value| json!({"key": key, "label": "Label", "ty": ty, "help": "Help", "later": 3});
    for (number, behavior) in (7..).zip(["manuscript", "bible", "note", "capture", "template"]) {
        let mut template = meta("template", None);
        template["template"] = json!({"kind": format!("kind-{number}"), "behavior": behavior,
            "icon": "article", "later": 4, "fields": [
                field("text", json!({"type": "text"})),
                field("number", json!({"type": "number"})),
                field("choice", json!({"type": "choice", "options": ["x", "y"]})),
                field("link", json!({"type": "link", "kind": "scene"})),
                field("links", json!({"type": "links", "kind": null}))]});
        all.push(page(number, &template));
    }
    all.push(json!({"state": "gone", "id": id(12), "deleted": 5, "later": 5}));
    let mut long = page(16, &meta("scene", Some("draft")));
    long["body"] = json!("A long synthetic paragraph, made up for tests. ".repeat(120));
    all.push(long);
    let mut numbers = page(17, &meta("note", None));
    numbers["later"] = json!({"ratio": 0.5, "big": 1e300, "negative": -2.25,
        "max": u64::MAX, "min": i64::MIN, "tiny": 5e-324});
    all.push(numbers);
    story_time(&mut all);
    all
}

/// Story time (from `format-2-c`): page 1 is dated, page 20 is a character with a life
/// span, and page 19 holds the story calendar.
fn story_time(all: &mut Vec<Value>) {
    all[0]["meta"]["story_date"] = json!({"start": {"day": 4512, "time": "dawn", "later": 11},
        "later": {"deep": [11]}});
    let mut calendar = meta("calendar", None);
    calendar["title"] = json!("Story calendar");
    calendar["calendar"] = json!({"months": [{"name": "Thaw", "days": 30, "later": 12},
        {"name": "", "days": 1}], "weekdays": ["Moonday", "Tideday"], "first_year": -3,
        "year_format": "Year # of the Tide", "later": 12});
    let mut character = meta("character", None);
    character["story_date"] = json!({"start": {"day": -9000},
        "end": {"day": 9000, "time": "23:59"}});
    all.extend([page(19, &calendar), page(20, &character)]);
}

/// Fills a new vault: the pages, a snapshot, a snapshot of the purged page 12 replaced by
/// its marker (from `format-2-b`), two devices, relationships (from `format-2-d`), marks
/// (from `format-2-e`), a conflict copy and a page written by three sessions, so its stamp
/// names three chains.
pub(super) fn fill(vault: &Arc<Vault>) {
    let mut store = VaultStore::new(Arc::clone(vault), 0);
    for record in pages() {
        match serde_json::from_value(record).unwrap() {
            PageRecord::Live(page) => store.put_page(&page).unwrap(),
            PageRecord::Gone(gone) => store.put_tombstone(&gone).unwrap(),
        }
    }
    let snapshot = json!({"id": id(13), "page": id(1), "label": "Draft 1", "taken": 6,
        "meta": meta("scene", Some("draft")), "body": "An older synthetic text.", "later": 6});
    let snapshot: Snapshot = serde_json::from_value(snapshot).unwrap();
    store.put_snapshot(&snapshot).unwrap();
    gone_snapshot(&mut store);
    marks(&mut store);
    devices(&mut store);
    super::relations::fill(vault, &mut store);
    copy_of_first(vault, &mut store);
    chains(vault);
    stamp_with_more(vault);
}

/// Two devices: one asked the other to lock, which answered; each with its build and
/// when it was last seen, and keys this version does not know (from `format-2-f`).
fn devices(store: &mut VaultStore) {
    let asking = json!({"device": id(14), "name": "Test device", "days": {"20783": 12},
        "bridge": {"text": "Next.", "written": 7, "page": id(1), "later": 7},
        "last_open": {"page": id(1), "cursor": 3, "at": 8, "later": 8}, "build": "0.5.0",
        "seen": 9, "lock_request": {"epoch": 2, "at": 9, "later": 9}, "later": 9});
    let answering = json!({"device": id(23), "name": "Second test device", "build": "0.5.0",
        "seen": 10, "lock_request": {"epoch": 1, "at": 5},
        "lock_ack": {"epoch": 2, "by": id(14), "at": 10, "later": 10}});
    for device in [asking, answering] {
        let device: DeviceState = serde_json::from_value(device).unwrap();
        store.put_device(&device).unwrap();
    }
}

/// Snapshot 18 of the purged page 12, then its marker, built on it (ADR 0016).
fn gone_snapshot(store: &mut VaultStore) {
    let snapshot = json!({"id": id(18), "page": id(12), "label": "Before the purge",
        "taken": 4, "meta": meta("scene", None), "body": "Purged synthetic text."});
    let snapshot: Snapshot = serde_json::from_value(snapshot).unwrap();
    store.put_snapshot(&snapshot).unwrap();
    let gone = json!({"id": id(18), "page": id(12), "deleted": 5, "later": 10});
    let gone: SnapshotTombstone = serde_json::from_value(gone).unwrap();
    store.put_snapshot_tombstone(&gone).unwrap();
}

/// Reading marks (ADR 0019): an open one, a done one with keys this version does not
/// know, one deleted after it was edited, so its marker is built on it, and a kept version.
fn marks(store: &mut VaultStore) {
    let anchor = json!({"quote": "Synthetic text", "prefix": "", "suffix": " 1: é",
        "offset": 0, "later": 11});
    let open = json!({"state": "live", "id": id(19), "page": id(1), "kind": "fix",
        "note": "A synthetic note.", "anchor": anchor, "created": 9, "updated": 9});
    let mut done = open.clone();
    done["id"] = json!(id(20));
    done["kind"] = json!("good");
    done["done"] = json!(10);
    done["later"] = json!({"deep": [1]});
    let mut deleted = open.clone();
    deleted["id"] = json!(id(21));
    deleted["kind"] = json!("check");
    let gone = json!({"state": "gone", "id": id(21), "page": id(1), "deleted": 11,
        "later": 12});
    let mut kept = open.clone();
    kept["id"] = json!(id(22));
    kept["note"] = json!("A version sync kept.");
    kept["conflict"] = json!(true);
    for record in [open, done, deleted, gone, kept] {
        let record: MarkRecord = serde_json::from_value(record).unwrap();
        store.put_mark(&record).unwrap();
    }
}

/// Gives the stamp of page 1 a key this version does not know; every rewrite keeps it.
fn stamp_with_more(vault: &Vault) {
    let raw: Id<()> = id(1).parse().unwrap();
    let plain = vault.read(ObjectKind::Page, &raw).unwrap().unwrap();
    let mut record: Value = serde_json::from_slice(&plain).unwrap();
    record["lineage"]["later"] = json!({"deep": [1, {"deeper": 0.5}]});
    let bytes = serde_json::to_vec(&record).unwrap();
    vault.write(ObjectKind::Page, &raw, &bytes).unwrap();
}

/// The page a live page record holds.
fn live(record: &Value) -> Page {
    match serde_json::from_value(record.clone()).unwrap() {
        PageRecord::Live(page) => *page,
        PageRecord::Gone(_) => panic!("not a live page"),
    }
}

/// The record of page `number` as stored, and its lineage.
fn stored(vault: &Vault, number: u8) -> (Page, Lineage) {
    let raw: Id<()> = id(number).parse().unwrap();
    let plain = vault.read(ObjectKind::Page, &raw).unwrap().unwrap();
    let json: Value = serde_json::from_slice(&plain).unwrap();
    let lineage = Lineage::of(&json);
    (live(&json), lineage)
}

/// A conflict copy of page 1, under the id every device would give it.
fn copy_of_first(vault: &Vault, store: &mut VaultStore) {
    let (mut page, lineage) = stored(vault, 1);
    let object = Object {
        kind: ObjectKind::Page,
        id: *page.id.as_bytes(),
    };
    page.id = object.copy_id(&lineage, 0).unwrap();
    page.meta.title.push_str(wa_api::saving::COPY_SUFFIX);
    page.meta.tags.push(wa_api::saving::CONFLICT_TAG.to_owned());
    store.put_page(&page).unwrap();
}

/// Page 15, written twice in one session and then once in each of two more.
fn chains(vault: &Arc<Vault>) {
    let mut first = page(15, &meta("scene", Some("idea")));
    let object = Object {
        kind: ObjectKind::Page,
        id: *first["id"]
            .as_str()
            .unwrap()
            .parse::<Id<()>>()
            .unwrap()
            .as_bytes(),
    };
    for session in 0..3 {
        let mut store = VaultStore::new(Arc::clone(vault), 0);
        if session > 0 {
            store.holds(object, stored(vault, 15).1);
        }
        for write in 0..(if session == 0 { 2 } else { 1 }) {
            first["body"] = json!(format!("Written in session {session}, write {write}."));
            store.put_page(&live(&first)).unwrap();
        }
    }
}
