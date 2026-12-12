//! The demo world: stable ids, resolved links, stats and the binder snapshot.

use core::fmt::Write as _;

use serde_json::{Value, json};
use wa_api::TreeNode;
use wa_domain::{FieldValue, LinkTarget, find_links};

use super::{NOW, Ws, ok};
use crate::{MemoryStore, Workspace, demo_page_id};

fn demo() -> Ws {
    Workspace::demo(MemoryStore::default(), NOW).unwrap()
}

fn outline(nodes: &[TreeNode], depth: usize, out: &mut String) {
    for node in nodes {
        let page = &node.page;
        let status = page
            .status
            .map_or_else(String::new, |status| format!(", {status:?}"));
        let indent = "  ".repeat(depth);
        let (title, kind, words) = (&page.title, &page.kind, page.words);
        writeln!(out, "{indent}{title} [{kind}{status}] {words} words").unwrap();
        outline(&node.children, depth + 1, out);
    }
}

#[test]
fn demo_binder_matches_the_snapshot() {
    let mut ws = demo();
    let tree = ok(&mut ws, "binder.tree", Value::Null);
    let nodes: Vec<TreeNode> = serde_json::from_value(tree).unwrap();
    let mut text = String::new();
    outline(&nodes, 0, &mut text);
    insta::assert_snapshot!("demo_binder", text);
}

#[test]
fn demo_ids_are_stable() {
    let first = demo();
    let second = demo();
    let keys: Vec<_> = first.state.pages.keys().collect();
    let again: Vec<_> = second.state.pages.keys().collect();
    assert_eq!(keys, again, "same ids every time");
    let pages = &first.state.pages;
    let opening = &pages[&demo_page_id("s_arrival")];
    assert_eq!(
        opening.meta.title, "Arrival by Tide",
        "fixture keys map to their pages"
    );
    let characters = &pages[&demo_page_id("template:character")];
    assert_eq!(
        characters.meta.title, "Characters",
        "templates have stable ids too"
    );
    let capture = &pages[&demo_page_id("inbox:0")];
    assert_eq!(
        capture.meta.kind.as_str(),
        "capture",
        "so do inbox captures"
    );
    assert_eq!(
        first.store().pages.len(),
        pages.len(),
        "everything is written"
    );
}

#[test]
fn demo_links_all_resolve() {
    let ws = demo();
    let pages = &ws.state.pages;
    for page in pages.values() {
        let title = &page.meta.title;
        assert!(!page.body.contains("[[#"), "{title} keeps no fixture links");
        for link in find_links(&page.body) {
            if let LinkTarget::Page(id) = link.target {
                assert!(pages.contains_key(&id), "{title} links to a page");
            }
        }
        for value in page.meta.fields.values() {
            let targets = match value {
                FieldValue::Link(id) => vec![*id],
                FieldValue::Links(ids) => ids.clone(),
                FieldValue::Text(_) | FieldValue::Number(_) | FieldValue::Choice(_) => Vec::new(),
            };
            assert!(
                targets.iter().all(|id| pages.contains_key(id)),
                "{title} fields resolve"
            );
        }
    }
}

#[test]
fn demo_backlinks_stats_bridge_and_inbox() {
    let mut ws = demo();
    let view = ok(&mut ws, "page.get", json!({"id": demo_page_id("maren")}));
    let from: Vec<&str> = view["backlinks"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|link| link["from"]["title"].as_str())
        .collect();
    let linked = from.contains(&"Iris Vantongeren") && from.contains(&"Gullmere Archive");
    assert!(linked, "body links and link fields: {from:?}");
    let week = ok(&mut ws, "stats.week", json!({"utc_offset_minutes": 0}));
    let days = [890, 210, 610, 380, 0, 0, 0];
    let expected = json!({"words_today": 380, "days_written": 4, "week": days});
    assert_eq!(week, expected, "Monday to Thursday, from both devices");
    let bridge = ok(&mut ws, "bridge.get", Value::Null);
    assert_eq!(
        bridge[0]["page"],
        json!(demo_page_id("s_flats")),
        "the bridge note's page"
    );
    let inbox = ok(&mut ws, "inbox.list", Value::Null);
    let newest = &inbox[0]["title"];
    assert_eq!(
        newest, "fog as a form of memory loss?",
        "the first capture is the newest"
    );
    assert_eq!(inbox.as_array().map(Vec::len), Some(3), "three captures");
}

#[test]
fn demo_shows_every_kind_of_continuity_finding() {
    let mut ws = demo();
    let found = ok(&mut ws, "continuity.list", Value::Null);
    let found = found.as_array().unwrap();
    let kinds = [
        "dangling_link",
        "undated",
        "after_death",
        "out_of_order",
        "relationship",
    ];
    for kind in kinds {
        assert!(
            found.iter().any(|it| it["kind"] == kind),
            "{kind} in {found:#?}"
        );
    }
}
