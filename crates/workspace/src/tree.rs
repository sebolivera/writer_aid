//! The page tree: sibling order, ranks for new positions, subtrees, ancestors, the binder.

use core::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use wa_api::{ApiError, TreeNode};
use wa_domain::{Behavior, Page, PageId, Rank};

use crate::ctx::Ctx;
use crate::state::{State, invalid};

/// Binder pages grouped by their parent in the binder.
type Groups<'a> = BTreeMap<Option<PageId>, Vec<&'a Page>>;

/// Sibling order: by rank, then by id when ranks tie.
pub(crate) fn order(a: &Page, b: &Page) -> Ordering {
    a.meta.rank.cmp(&b.meta.rank).then_with(|| a.id.cmp(&b.id))
}

/// Children of `parent` of any kind, trashed included, in order, leaving out `except`.
pub(crate) fn siblings(
    state: &State,
    parent: Option<PageId>,
    except: Option<PageId>,
) -> Vec<&Page> {
    let mut found: Vec<&Page> = state
        .pages
        .values()
        .filter(|page| page.meta.parent == parent && Some(page.id) != except)
        .collect();
    found.sort_by(|a, b| order(a, b));
    found
}

/// Rank placing a page under `parent` right after `after`, or last when `after` is `None`.
pub(crate) fn rank_after(
    state: &State,
    parent: Option<PageId>,
    after: Option<PageId>,
    except: Option<PageId>,
) -> Result<Rank, ApiError> {
    let kids = siblings(state, parent, except);
    let Some(after) = after else {
        return Ok(Rank::between(kids.last().map(|page| &page.meta.rank), None));
    };
    let at = position(&kids, after)?;
    let next = kids.get(at + 1).map(|page| &page.meta.rank);
    Ok(Rank::between(
        kids.get(at).map(|page| &page.meta.rank),
        next,
    ))
}

/// Rank placing a page under `parent` right before `before`, or last when `before` is `None`.
pub(crate) fn rank_before(
    state: &State,
    parent: Option<PageId>,
    before: Option<PageId>,
    except: Option<PageId>,
) -> Result<Rank, ApiError> {
    let kids = siblings(state, parent, except);
    let Some(before) = before else {
        return Ok(Rank::between(kids.last().map(|page| &page.meta.rank), None));
    };
    let at = position(&kids, before)?;
    let previous = at.checked_sub(1).and_then(|index| kids.get(index));
    let high = kids.get(at).map(|page| &page.meta.rank);
    Ok(Rank::between(previous.map(|page| &page.meta.rank), high))
}

/// Gives distinct ranks to children of `parent` that share one (sync can leave ties),
/// so a page can then be placed between any two of them. Order is kept; `except` is skipped.
pub(crate) fn untie(
    cx: &mut Ctx<'_>,
    parent: Option<PageId>,
    except: Option<PageId>,
) -> Result<(), ApiError> {
    let kids: Vec<Page> = siblings(cx.state, parent, except)
        .into_iter()
        .cloned()
        .collect();
    let mut previous: Option<Rank> = None;
    for (at, kid) in kids.iter().enumerate() {
        let tied = previous
            .as_ref()
            .filter(|low| kid.meta.rank <= **low)
            .cloned();
        let Some(low) = tied else {
            previous = Some(kid.meta.rank.clone());
            continue;
        };
        let next = kids
            .get(at + 1..)
            .unwrap_or_default()
            .iter()
            .map(|page| &page.meta.rank)
            .find(|rank| **rank > low);
        let rank = Rank::between(Some(&low), next);
        let mut moved = kid.clone();
        moved.meta.rank = rank.clone();
        moved.meta.updated = cx.now;
        cx.put_page(moved)?;
        previous = Some(rank);
    }
    Ok(())
}

fn position(kids: &[&Page], id: PageId) -> Result<usize, ApiError> {
    kids.iter()
        .position(|page| page.id == id)
        .ok_or_else(|| invalid("that sibling is not under the given parent"))
}

/// `root`, then every page below it reached through children for which `follow` holds.
pub(crate) fn subtree(state: &State, root: PageId, follow: impl Fn(&Page) -> bool) -> Vec<PageId> {
    let mut children: BTreeMap<PageId, Vec<&Page>> = BTreeMap::new();
    for page in state.pages.values() {
        if let Some(parent) = page.meta.parent {
            children.entry(parent).or_default().push(page);
        }
    }
    let mut found = vec![root];
    let mut seen = BTreeSet::from([root]);
    let mut at = 0;
    while let Some(id) = found.get(at).copied() {
        at += 1;
        for kid in children.get(&id).into_iter().flatten() {
            if follow(kid) && seen.insert(kid.id) {
                found.push(kid.id);
            }
        }
    }
    found
}

/// The ancestors of a page, root first. Stops at a missing parent or a cycle.
pub(crate) fn ancestors(state: &State, id: PageId) -> Vec<&Page> {
    let mut chain = Vec::new();
    let mut seen = BTreeSet::from([id]);
    let mut next = state.pages.get(&id).and_then(|page| page.meta.parent);
    while let Some(parent) = next.filter(|parent| seen.insert(*parent)) {
        let Some(page) = state.pages.get(&parent) else {
            break;
        };
        chain.push(page);
        next = page.meta.parent;
    }
    chain.reverse();
    chain
}

/// Whether `id` is `root` or lies somewhere below it.
pub(crate) fn is_within(state: &State, id: PageId, root: PageId) -> bool {
    id == root || ancestors(state, id).iter().any(|page| page.id == root)
}

/// The binder: live manuscript pages under their nearest live manuscript parent.
///
/// Top-level pages come first. Pages whose parent is missing, trashed or not in the
/// manuscript follow as extra roots; a cycle left by sync is cut at its first page,
/// so every live manuscript page appears exactly once.
pub(crate) fn binder(state: &State) -> Vec<TreeNode> {
    let pages: BTreeMap<PageId, &Page> = state
        .pages
        .values()
        .filter(|page| page.meta.trashed.is_none())
        .filter(|page| state.behavior(&page.meta.kind) == Behavior::Manuscript)
        .map(|page| (page.id, page))
        .collect();
    let mut groups: Groups<'_> = BTreeMap::new();
    for page in pages.values() {
        match page.meta.parent {
            Some(parent) if !pages.contains_key(&parent) => {},
            parent => groups.entry(parent).or_default().push(page),
        }
    }
    for kids in groups.values_mut() {
        kids.sort_by(|a, b| order(a, b));
    }
    let mut rest: Vec<&Page> = pages.into_values().collect();
    rest.sort_by(|a, b| order(a, b));
    let mut seen = BTreeSet::new();
    let mut roots = Vec::new();
    for page in groups.get(&None).into_iter().flatten().chain(&rest) {
        if seen.insert(page.id) {
            roots.push(node(state, page, &groups, &mut seen));
        }
    }
    roots
}

fn node(state: &State, page: &Page, groups: &Groups<'_>, seen: &mut BTreeSet<PageId>) -> TreeNode {
    let mut children = Vec::new();
    for kid in groups.get(&Some(page.id)).into_iter().flatten() {
        if seen.insert(kid.id) {
            children.push(node(state, kid, groups, seen));
        }
    }
    TreeNode {
        page: state.summary(page),
        children,
    }
}

/// Page ids of a tree, depth first.
pub(crate) fn flatten(nodes: &[TreeNode], out: &mut Vec<PageId>) {
    for node in nodes {
        out.push(node.page.id);
        flatten(&node.children, out);
    }
}
