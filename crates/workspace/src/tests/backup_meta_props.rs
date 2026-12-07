//! Round trip of everything a page holds: a random vault with statuses, synopses, tags,
//! aliases, every field type (keys like `id` or `snapshot-of` too), templates, unknown keys,
//! odd titles and extreme times is exported and imported into an empty vault; every page
//! and snapshot comes back the same but for its id.

use std::collections::BTreeMap;

use proptest::prelude::ProptestConfig;
use proptest::{collection, proptest};
use serde_json::json;
use wa_domain::{Page, PageId, Snapshot, SnapshotId};

use super::backup_meta_gen::{build, page};
use super::{Ws, ok};
use crate::{Loaded, MemoryStore, Workspace};

fn export(ws: &mut Ws) -> BTreeMap<String, String> {
    let files = ok(ws, "export.backup", json!({"scope": {"type": "vault"}}))["files"].clone();
    serde_json::from_value::<Vec<(String, String)>>(files)
        .unwrap()
        .into_iter()
        .collect()
}

fn open(pages: Vec<Page>, snapshots: Vec<Snapshot>) -> Ws {
    let loaded = Loaded {
        pages,
        snapshots,
        ..Loaded::default()
    };
    Workspace::open(
        loaded,
        super::me(),
        "Desk".to_owned(),
        MemoryStore::default(),
    )
}

/// Old id text to new id text, from the `id` line of the file at the same path.
fn renames(
    first: &BTreeMap<String, String>,
    second: &BTreeMap<String, String>,
) -> Vec<(String, String)> {
    let id = |text: &str| {
        text.lines()
            .find_map(|l| l.strip_prefix("id: \"")?.get(..26))
            .map(str::to_owned)
    };
    first
        .iter()
        .filter_map(|(path, text)| Some((id(text)?, id(second.get(path)?)?)))
        .collect()
}

/// `value` as JSON, with every old id replaced by its new one.
fn renamed(value: &impl serde::Serialize, map: &[(String, String)]) -> serde_json::Value {
    let text = serde_json::to_string(value).unwrap();
    let text = map
        .iter()
        .fold(text, |text, (old, new)| text.replace(old, new));
    serde_json::from_str(&text).unwrap()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    #[test]
    fn every_page_and_snapshot_comes_back_but_its_id(gens in collection::vec(page(), 1..10)) {
        let (pages, snapshots) = build(&gens);
        let mut ws = open(pages, snapshots);
        let first = export(&mut ws);
        let mut copy = open(Vec::new(), Vec::new());
        let files: Vec<(&String, &String)> = first.iter().collect();
        let report = ok(&mut copy, "import.files", json!({"files": files, "parent": null}));
        assert_eq!(report["skipped"], json!([]), "nothing skipped");
        let map = renames(&first, &export(&mut copy));
        assert_eq!(map.len(), ws.state.pages.len() + ws.state.snapshots.len(), "every file paired");
        for page in ws.state.pages.values() {
            let expected = renamed(page, &map);
            let id: PageId = serde_json::from_value(expected["id"].clone()).unwrap();
            assert_eq!(serde_json::to_value(&copy.state.pages[&id]).unwrap(), expected, "{}", page.meta.title);
        }
        for snapshot in ws.state.snapshots.values() {
            let expected = renamed(snapshot, &map);
            let id: SnapshotId = serde_json::from_value(expected["id"].clone()).unwrap();
            assert_eq!(serde_json::to_value(&copy.state.snapshots[&id]).unwrap(), expected, "{}", snapshot.label);
        }
    }
}
