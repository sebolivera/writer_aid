//! Round trip: a random vault exported, imported into an empty vault and exported again gives
//! the same files, but for the new ids. Trashed pages are never in a backup, so none here.

use std::collections::BTreeMap;

use proptest::prelude::{ProptestConfig, Strategy};
use proptest::{collection, prop_oneof, proptest};
use serde_json::json;
use wa_domain::PageId;

use super::{Ws, at, call_at, fresh, ok, seen};
use crate::{Loaded, MemoryStore, Workspace};

#[derive(Clone, Debug)]
enum Op {
    Page { kind: usize, parent: usize },
    Text { page: usize, to: usize, label: bool },
    Groups { page: usize, to: usize },
    Snapshot { page: usize },
}

const KINDS: [&str; 5] = ["scene", "chapter", "character", "note", "place"];

fn op() -> impl Strategy<Value = Op> {
    let n = || 0..64_usize;
    prop_oneof![
        (0..KINDS.len(), n()).prop_map(|(kind, parent)| Op::Page { kind, parent }),
        (n(), n(), proptest::bool::ANY).prop_map(|(page, to, label)| Op::Text { page, to, label }),
        (n(), n()).prop_map(|(page, to)| Op::Groups { page, to }),
        n().prop_map(|page| Op::Snapshot { page }),
    ]
}

fn nth(ws: &Ws, at: usize) -> PageId {
    let all: Vec<PageId> = ws.state.pages.keys().copied().collect();
    all[at % all.len()]
}

fn apply(ws: &mut Ws, op: &Op, count: usize) {
    let now = at(i64::try_from(count).unwrap() * 1000);
    let call = |on: &mut Ws, name: &str, args| call_at(on, name, args, now);
    let result = match *op {
        Op::Page { kind, parent } => {
            let parent = (kind < 2).then(|| nth(ws, parent));
            let args = json!({"kind": KINDS[kind], "title": format!("Page {count}"),
                "parent": parent, "after": null});
            call(ws, "page.create", args)
        },
        Op::Text { page, to, label } => {
            let to = nth(ws, to);
            let text = if label {
                format!("[[@{to}|a name]]")
            } else {
                format!("[[@{to}]]")
            };
            let args = seen(
                ws,
                json!({"id": nth(ws, page), "body": format!("Text {count}, {text}.\n")}),
            );
            call(ws, "page.save_text", args)
        },
        Op::Groups { page, to } => {
            let id = nth(ws, page);
            let mut meta =
                serde_json::to_value(wa_api::EditableMeta::of(&ws.state.pages[&id].meta)).unwrap();
            meta["fields"]["groups"] = json!({"type": "links", "value": [nth(ws, to)]});
            let args = seen(ws, json!({"id": id, "meta": meta}));
            call(ws, "page.save_details", args)
        },
        Op::Snapshot { page } => call(
            ws,
            "snapshot.take",
            json!({"id": nth(ws, page), "label": format!("S{count}")}),
        ),
    };
    drop(result);
}

fn empty() -> Ws {
    Workspace::open(
        Loaded::default(),
        super::me(),
        "Desk".to_owned(),
        MemoryStore::default(),
    )
}

fn export(ws: &mut Ws) -> BTreeMap<String, String> {
    let files = ok(ws, "export.backup", json!({"scope": {"type": "vault"}}))["files"].clone();
    serde_json::from_value::<Vec<(String, String)>>(files)
        .unwrap()
        .into_iter()
        .collect()
}

/// The value of the first `id: "…"` line of a file.
fn id_line(content: &str) -> Option<&str> {
    let line = content.lines().find(|line| line.starts_with("id: \""))?;
    line.get(5..31)
}

/// `before` with every page and snapshot id replaced by the one at the same path in `after`.
fn renamed(
    before: &BTreeMap<String, String>,
    after: &BTreeMap<String, String>,
) -> BTreeMap<String, String> {
    let pairs: Vec<(&str, &str)> = before
        .iter()
        .filter_map(|(path, content)| Some((id_line(content)?, id_line(after.get(path)?)?)))
        .collect();
    let swap = |content: &String| {
        pairs
            .iter()
            .fold(content.clone(), |text, (old, new)| text.replace(old, new))
    };
    before
        .iter()
        .map(|(path, content)| (path.clone(), swap(content)))
        .collect()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    #[test]
    fn export_import_export_gives_the_same_files(ops in collection::vec(op(), 0..24)) {
        let mut ws = fresh();
        for (count, op) in ops.iter().enumerate() {
            apply(&mut ws, op, count);
        }
        let first = export(&mut ws);
        let mut copy = empty();
        let files: Vec<(&String, &String)> = first.iter().collect();
        let report = ok(&mut copy, "import.files", json!({"files": files, "parent": null}));
        assert_eq!(report["skipped"], json!([]), "nothing skipped");
        let second = export(&mut copy);
        let renamed = renamed(&first, &second);
        assert_eq!(renamed.keys().collect::<Vec<_>>(), second.keys().collect::<Vec<_>>(), "same paths");
        for (path, content) in &second {
            assert_eq!(&renamed[path], content, "{path} is the same but the ids");
        }
        let old: Vec<&PageId> = ws.state.pages.keys().collect();
        assert!(copy.state.pages.keys().all(|id| !old.contains(&id)), "new ids");
    }
}
