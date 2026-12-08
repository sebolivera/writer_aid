//! Purging a page replaces its snapshots by markers (ADR 0016); nothing else goes.

use serde_json::{Value, json};
use wa_domain::{Extra, PageId, Snapshot, SnapshotId, SnapshotRecord};

use super::{NOW, Ws, at, call, create, fresh, id_of, ok, pid, reopened, write};

fn take(ws: &mut Ws, page: &Value, label: &str) -> SnapshotId {
    let id = ok(ws, "snapshot.take", json!({"id": page, "label": label}));
    id.as_str().unwrap().parse().unwrap()
}

fn listed(ws: &mut Ws, page: &Value) -> usize {
    let list = ok(ws, "snapshot.list", json!({"id": page}));
    list.as_array().unwrap().len()
}

fn purge(ws: &mut Ws, page: &Value) -> Result<Value, wa_api::ApiError> {
    ok(ws, "page.trash", json!({"id": page}));
    call(ws, "page.purge", json!({"id": page}))
}

#[test]
fn purging_a_page_replaces_its_snapshots_and_its_childrens_by_markers() {
    let mut ws = fresh();
    let chapter = id_of(&ws, "Chapter 1");
    let scene = id_of(&ws, "Scene 1");
    let scene_id = pid(&ws, "Scene 1");
    let other = create(&mut ws, "note", "Kept", &Value::Null);
    write(&mut ws, &scene, "Synthetic text that goes.");
    let mut gone = [take(&mut ws, &chapter, "a"), take(&mut ws, &scene, "b")];
    let kept = take(&mut ws, &other, "c");
    purge(&mut ws, &chapter).unwrap();
    let store = ws.store();
    let markers: Vec<SnapshotId> = store.snapshot_tombstones.keys().copied().collect();
    let scene_marker = &store.snapshot_tombstones[&gone[1]];
    assert_eq!((scene_marker.page, scene_marker.deleted), (scene_id, NOW));
    gone.sort();
    assert_eq!(markers, gone, "one marker per snapshot of a purged page");
    let snapshots: Vec<SnapshotId> = store.snapshots.keys().copied().collect();
    assert_eq!(snapshots, [kept], "other pages' snapshots untouched");
    let mut again = reopened(&ws);
    assert_eq!(listed(&mut again, &other), 1, "after an unlock too");
    assert_eq!(again.purge_leftover_snapshots(at(1)), Ok(0), "none left");
}

#[test]
fn restoring_from_the_trash_before_a_purge_keeps_every_snapshot() {
    let mut ws = fresh();
    let scene = id_of(&ws, "Scene 1");
    take(&mut ws, &scene, "a");
    ok(&mut ws, "page.trash", json!({"id": scene}));
    ok(&mut ws, "page.restore", json!({"id": scene}));
    assert_eq!(listed(&mut ws, &scene), 1, "still there");
    assert!(ws.store().snapshot_tombstones.is_empty(), "no marker");
    assert_eq!(ws.purge_leftover_snapshots(at(1)), Ok(0), "nothing to do");
}

#[test]
fn a_snapshot_that_arrives_after_the_purge_is_replaced_once() {
    let mut ws = fresh();
    let scene = id_of(&ws, "Scene 1");
    let page: PageId = pid(&ws, "Scene 1");
    let meta = ws.store().pages[&page].meta.clone();
    let before = ws.store().snapshots.len();
    purge(&mut ws, &scene).unwrap();
    let late = Snapshot {
        id: SnapshotId::from_bytes([9; 16]),
        page,
        label: "Taken elsewhere before it heard".to_owned(),
        taken: NOW,
        meta,
        body: "Synthetic text from another device.".to_owned(),
        extra: Extra::new(),
    };
    ws.apply_snapshot(SnapshotRecord::Live(Box::new(late.clone())));
    assert_eq!(ws.purge_leftover_snapshots(at(1)), Ok(1), "it goes");
    assert_eq!(ws.purge_leftover_snapshots(at(2)), Ok(0), "once");
    assert!(ws.store().snapshot_tombstones.contains_key(&late.id));
    assert_eq!(ws.store().snapshots.len(), before, "nothing else");
}

#[test]
fn a_marker_that_fails_never_stops_the_purge_of_the_children() {
    let mut ws = fresh();
    let chapter = id_of(&ws, "Chapter 1");
    let scene = pid(&ws, "Scene 1");
    let snapshot = take(&mut ws, &chapter, "a");
    ws.store_mut().refuse_snapshots.insert(snapshot);
    let purged = purge(&mut ws, &chapter);
    assert!(purged.is_ok(), "the purge is whole: {purged:?}");
    assert!(
        ws.store().tombstones.contains_key(&scene),
        "the child went too"
    );
    assert!(
        ws.store().snapshots.contains_key(&snapshot),
        "the marker waits"
    );
    ws.store_mut().refuse_snapshots.clear();
    let mut again = reopened(&ws);
    assert_eq!(
        again.purge_leftover_snapshots(at(1)),
        Ok(1),
        "after an unlock"
    );
    assert!(again.store().snapshot_tombstones.contains_key(&snapshot));
}

#[test]
fn a_snapshot_that_cannot_be_written_never_blocks_the_others() {
    let mut ws = fresh();
    let scene = id_of(&ws, "Scene 1");
    let page = pid(&ws, "Scene 1");
    let meta = ws.store().pages[&page].meta.clone();
    purge(&mut ws, &scene).unwrap();
    let ids = [1, 2].map(|byte| SnapshotId::from_bytes([byte; 16]));
    for id in ids {
        let late = Snapshot {
            id,
            page,
            label: "Late".to_owned(),
            taken: NOW,
            meta: meta.clone(),
            body: "Synthetic.".to_owned(),
            extra: Extra::new(),
        };
        ws.apply_snapshot(SnapshotRecord::Live(Box::new(late)));
    }
    ws.store_mut().refuse_snapshots.insert(ids[0]);
    assert!(
        ws.purge_leftover_snapshots(at(1)).is_err(),
        "the refusal is told"
    );
    let markers: Vec<SnapshotId> = ws.store().snapshot_tombstones.keys().copied().collect();
    assert_eq!(markers, [ids[1]], "the next one still went");
    ws.store_mut().refuse_snapshots.clear();
    assert_eq!(
        ws.purge_leftover_snapshots(at(2)),
        Ok(1),
        "the first, later"
    );
}

#[test]
fn a_snapshot_that_can_no_longer_be_read_is_forgotten_without_a_write() {
    let mut ws = fresh();
    let scene = id_of(&ws, "Scene 1");
    let snapshot = take(&mut ws, &scene, "a");
    let writes = ws.store().writes;
    ws.forget_snapshot(snapshot);
    assert_eq!(listed(&mut ws, &scene), 0, "no longer shown");
    assert_eq!(ws.store().writes, writes, "nothing written");
    purge(&mut ws, &scene).unwrap();
    assert!(
        ws.store().snapshot_tombstones.is_empty(),
        "never written over"
    );
}
