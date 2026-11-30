//! Random create/move/trash/restore sequences keep the tree acyclic and siblings ordered.

use std::collections::{BTreeMap, BTreeSet};

use proptest::prelude::{Just, ProptestConfig, Strategy};
use proptest::{collection, option, prop_oneof, proptest};
use serde_json::{Value, json};
use wa_api::{ApiError, TreeNode};
use wa_domain::{Behavior, PageId, Rank};

use super::{Ws, call, ok};
use crate::tree;
use crate::{Loaded, MemoryStore, Workspace};

#[derive(Clone, Debug)]
enum Op {
    Create {
        parent: Option<usize>,
        after: Option<usize>,
    },
    Move {
        page: usize,
        parent: Option<usize>,
        before: Option<usize>,
    },
    Trash(usize),
    Restore(usize),
}

/// A successful move to check: the page and the sibling it should now precede.
type Placed = Option<(PageId, Option<PageId>)>;

fn op() -> impl Strategy<Value = Op> {
    let pick = || option::of(0..64_usize);
    prop_oneof![
        (pick(), pick()).prop_map(|(parent, after)| Op::Create { parent, after }),
        (0..64_usize, pick(), pick()).prop_map(|(page, parent, before)| Op::Move {
            page,
            parent,
            before
        }),
        (0..64_usize).prop_map(Op::Trash),
        (0..64_usize).prop_map(Op::Restore),
        Just(Op::Create {
            parent: None,
            after: None
        }),
    ]
}

fn empty() -> Ws {
    Workspace::open(
        Loaded::default(),
        super::me(),
        "Desk".to_owned(),
        MemoryStore::default(),
    )
}

fn nth(ws: &Ws, index: Option<usize>) -> Option<PageId> {
    let at = index?;
    let all: Vec<PageId> = ws.state.pages.keys().copied().collect();
    all.get(at % all.len().max(1)).copied()
}

/// A child of `parent`, picked by `index`, so most placements are valid.
fn child(ws: &Ws, parent: Option<PageId>, index: Option<usize>) -> Option<PageId> {
    let at = index?;
    let kids = tree::siblings(&ws.state, parent, None);
    kids.get(at % kids.len().max(1)).map(|page| page.id)
}

fn apply(ws: &mut Ws, op: &Op) -> (Result<Value, ApiError>, Placed) {
    match *op {
        Op::Create { parent, after } => {
            let parent = nth(ws, parent);
            let after = child(ws, parent, after);
            let args = json!({"kind": "scene", "title": "", "parent": parent, "after": after});
            (call(ws, "page.create", args), None)
        },
        Op::Move {
            page,
            parent,
            before,
        } => {
            let (page, parent) = (nth(ws, Some(page)), nth(ws, parent));
            let before = child(ws, parent, before);
            let args = json!({"id": page, "parent": parent, "before": before});
            (call(ws, "page.move", args), page.map(|id| (id, before)))
        },
        Op::Trash(page) => (
            call(ws, "page.trash", json!({"id": nth(ws, Some(page))})),
            None,
        ),
        Op::Restore(page) => (
            call(ws, "page.restore", json!({"id": nth(ws, Some(page))})),
            None,
        ),
    }
}

fn check_acyclic(ws: &Ws) {
    for id in ws.state.pages.keys() {
        let mut seen = BTreeSet::from([*id]);
        let mut next = ws.state.pages[id].meta.parent;
        while let Some(parent) = next {
            assert!(seen.insert(parent), "a cycle through {parent:?}");
            next = ws
                .state
                .pages
                .get(&parent)
                .and_then(|page| page.meta.parent);
        }
    }
}

/// Pages sharing a parent appear in strict rank order; each page appears once.
fn check_ranks(ws: &Ws, nodes: &[TreeNode], seen: &mut BTreeSet<PageId>) {
    let mut last: BTreeMap<Option<PageId>, &Rank> = BTreeMap::new();
    for node in nodes {
        let meta = &ws.state.pages[&node.page.id].meta;
        if let Some(previous) = last.insert(meta.parent, &meta.rank) {
            assert!(*previous < meta.rank, "siblings in strict rank order");
        }
        assert!(seen.insert(node.page.id), "{:?} appears once", node.page.id);
        check_ranks(ws, &node.children, seen);
    }
}

fn check_binder(ws: &mut Ws) {
    let nodes: Vec<TreeNode> = serde_json::from_value(ok(ws, "binder.tree", Value::Null)).unwrap();
    let mut seen = BTreeSet::new();
    check_ranks(ws, &nodes, &mut seen);
    let live: BTreeSet<PageId> = ws
        .state
        .pages
        .values()
        .filter(|page| page.meta.trashed.is_none())
        .filter(|page| ws.state.behavior(&page.meta.kind) == Behavior::Manuscript)
        .map(|page| page.id)
        .collect();
    assert_eq!(seen, live, "every live manuscript page is in the binder");
}

fn check_moved(ws: &Ws, moved: PageId, before: Option<PageId>) {
    let parent = ws.state.pages[&moved].meta.parent;
    let order: Vec<PageId> = tree::siblings(&ws.state, parent, None)
        .iter()
        .map(|page| page.id)
        .collect();
    let at = order.iter().position(|id| *id == moved).unwrap();
    assert_eq!(
        order.get(at + 1).copied(),
        before,
        "placed right before its new neighbour"
    );
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(96))]

    #[test]
    fn tree_stays_acyclic_and_ordered(ops in collection::vec(op(), 1..40)) {
        let mut ws = empty();
        for op in &ops {
            let (result, placed) = apply(&mut ws, op);
            if let Err(err) = &result {
                assert!(matches!(err, ApiError::Invalid(_) | ApiError::NotFound), "{err:?}");
            } else if let Some((id, before)) = placed {
                check_moved(&ws, id, before);
            }
            check_acyclic(&ws);
            check_binder(&mut ws);
        }
    }
}
