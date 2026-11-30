//! Siblings that share a rank (left by sync) still take a page between any two of them.

use proptest::prelude::{ProptestConfig, Strategy};
use proptest::{collection, proptest};
use serde_json::json;
use wa_domain::{PageId, Rank};

use super::{Ws, ok};
use crate::tree;
use crate::{Loaded, MemoryStore, Workspace};

fn tied_workspace(ranks: &[&str]) -> Ws {
    let mut ws = Workspace::open(
        Loaded::default(),
        super::me(),
        "Desk".to_owned(),
        MemoryStore::default(),
    );
    for _ in ranks {
        ok(
            &mut ws,
            "page.create",
            json!({"kind": "scene", "title": "", "parent": null}),
        );
    }
    let ids: Vec<PageId> = ws.state.pages.keys().copied().collect();
    for (id, rank) in ids.iter().zip(ranks) {
        if let Some(page) = ws.state.pages.get_mut(id) {
            page.meta.rank = Rank::parse(rank).unwrap();
        }
    }
    ws
}

fn order(ws: &Ws) -> Vec<PageId> {
    let kids = tree::siblings(&ws.state, None, None);
    let ranks: Vec<&Rank> = kids.iter().map(|page| &page.meta.rank).collect();
    assert!(
        ranks.is_sorted_by(|a, b| a < b),
        "distinct ranks: {ranks:?}"
    );
    kids.iter().map(|page| page.id).collect()
}

fn ranks() -> impl Strategy<Value = Vec<&'static str>> {
    collection::vec(proptest::sample::select(vec!["V", "V", "W", "z"]), 2..8)
}

#[test]
fn create_between_two_tied_siblings() {
    let mut ws = tied_workspace(&["V", "V"]);
    let first = tree::siblings(&ws.state, None, None)[0].id;
    let args = json!({"kind": "scene", "title": "", "parent": null, "after": first});
    let new: PageId = serde_json::from_value(ok(&mut ws, "page.create", args)).unwrap();
    let ids = order(&ws);
    assert_eq!(ids.get(1), Some(&new), "right after the first tied sibling");
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn create_after_any_sibling(ranks in ranks(), pick in 0..8_usize) {
        let mut ws = tied_workspace(&ranks);
        let before = tree::siblings(&ws.state, None, None);
        let after = before[pick % before.len()].id;
        let args = json!({"kind": "scene", "title": "", "parent": null, "after": after});
        let new: PageId = serde_json::from_value(ok(&mut ws, "page.create", args)).unwrap();
        let ids = order(&ws);
        let at = ids.iter().position(|id| *id == after).unwrap();
        assert_eq!(ids.get(at + 1), Some(&new), "placed right after {after:?}");
    }

    #[test]
    fn move_before_any_sibling(ranks in ranks(), page in 0..8_usize, target in 0..8_usize) {
        let mut ws = tied_workspace(&ranks);
        let kids: Vec<PageId> = tree::siblings(&ws.state, None, None).iter().map(|p| p.id).collect();
        let (page, before) = (kids[page % kids.len()], kids[target % kids.len()]);
        if page != before {
            ok(&mut ws, "page.move", json!({"id": page, "parent": null, "before": before}));
            let ids = order(&ws);
            let at = ids.iter().position(|id| *id == page).unwrap();
            assert_eq!(ids.get(at + 1), Some(&before), "placed right before {before:?}");
        }
    }
}
