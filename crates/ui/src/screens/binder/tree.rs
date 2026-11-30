//! The binder tree as rows: flattened in reading order with what the row actions need
//! (siblings, parents), word totals, and where moves and new pages go.

use wa_api::{CreatePage, MovePage, PageSummary, TreeNode};
use wa_domain::{KindKey, PageId, builtin};

/// One row of the binder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// The page.
    pub page: PageSummary,
    /// Indentation level (0 at the top of the list).
    pub depth: u32,
    /// Parent page (the book for top rows of a one-book binder).
    pub parent: Option<PageId>,
    /// The parent's parent.
    pub grandparent: Option<PageId>,
    /// The sibling after the parent (where an outdented page goes).
    pub parent_next: Option<PageId>,
    /// The sibling before.
    pub prev: Option<PageId>,
    /// The sibling after.
    pub next: Option<PageId>,
    /// The sibling after the next one.
    pub after_next: Option<PageId>,
    /// How many children it has.
    pub children: usize,
    /// Words in the page and everything below it.
    pub total: u32,
    /// Its ancestors in the list, root first (a folded one hides the row).
    pub ancestors: Vec<PageId>,
}

/// The binder: the book shown in the header when there is exactly one, and the rows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Outline {
    /// The single book, if the binder holds exactly one.
    pub book: Option<PageSummary>,
    /// Every row in reading order.
    pub rows: Vec<Row>,
}

/// Where a row moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Before the sibling above.
    Up,
    /// After the sibling below.
    Down,
    /// Into the sibling above, as its last child.
    Indent,
    /// Out of its parent, right after it.
    Outdent,
}

struct Level<'a> {
    parent: Option<PageId>,
    grandparent: Option<PageId>,
    parent_next: Option<PageId>,
    depth: u32,
    ancestors: &'a [PageId],
}

/// The rows of a binder tree; one book at the top moves into the header.
pub fn outline(tree: &[TreeNode]) -> Outline {
    let mut rows = Vec::new();
    match tree {
        [book] if book.page.kind.as_str() == builtin::BOOK => {
            let top = Level {
                parent: Some(book.page.id),
                grandparent: None,
                parent_next: None,
                depth: 0,
                ancestors: &[],
            };
            walk(&book.children, &top, &mut rows);
            Outline {
                book: Some(book.page.clone()),
                rows,
            }
        },
        _ => {
            let top = Level {
                parent: None,
                grandparent: None,
                parent_next: None,
                depth: 0,
                ancestors: &[],
            };
            walk(tree, &top, &mut rows);
            Outline { book: None, rows }
        },
    }
}

fn walk(nodes: &[TreeNode], level: &Level<'_>, rows: &mut Vec<Row>) {
    for (at, node) in nodes.iter().enumerate() {
        let sibling = |offset: usize| nodes.get(at.saturating_add(offset)).map(|n| n.page.id);
        let prev = at
            .checked_sub(1)
            .and_then(|before| nodes.get(before))
            .map(|n| n.page.id);
        rows.push(Row {
            page: node.page.clone(),
            depth: level.depth,
            parent: level.parent,
            grandparent: level.grandparent,
            parent_next: level.parent_next,
            prev,
            next: sibling(1),
            after_next: sibling(2),
            children: node.children.len(),
            total: total(node),
            ancestors: level.ancestors.to_vec(),
        });
        let mut ancestors = level.ancestors.to_vec();
        ancestors.push(node.page.id);
        let below = Level {
            parent: Some(node.page.id),
            grandparent: level.parent,
            parent_next: sibling(1),
            depth: level.depth.saturating_add(1),
            ancestors: &ancestors,
        };
        walk(&node.children, &below, rows);
    }
}

/// Words in a node and everything below it.
pub fn total(node: &TreeNode) -> u32 {
    node.children.iter().fold(node.page.words, |sum, child| {
        sum.saturating_add(total(child))
    })
}

/// The move that takes `row` one step; `None` where there is no room.
pub fn step(row: &Row, step: Step) -> Option<MovePage> {
    let id = row.page.id;
    let (parent, before) = match step {
        Step::Up => (row.parent, Some(row.prev?)),
        Step::Down => {
            row.next?;
            (row.parent, row.after_next)
        },
        Step::Indent => (Some(row.prev?), None),
        Step::Outdent if row.depth > 0 => (row.grandparent, row.parent_next),
        Step::Outdent => return None,
    };
    Some(MovePage { id, parent, before })
}

/// The kind that holds pages of `kind` in a manuscript: chapters hold scenes, and so on.
pub fn holder(kind: &str) -> Option<&'static str> {
    match kind {
        builtin::SCENE => Some(builtin::CHAPTER),
        builtin::CHAPTER => Some(builtin::PART),
        builtin::PART => Some(builtin::BOOK),
        _ => None,
    }
}

/// The kind that goes inside pages of `kind`: books hold parts, and so on.
pub fn held(kind: &str) -> Option<&'static str> {
    match kind {
        builtin::BOOK => Some(builtin::PART),
        builtin::PART => Some(builtin::CHAPTER),
        builtin::CHAPTER => Some(builtin::SCENE),
        _ => None,
    }
}

/// Where a new page of `kind` goes.
///
/// After the open page or its nearest ancestor of that kind; else at the end of the nearest
/// page that holds it (around the open page, or the last one); else at the end of the book.
pub fn place(outline: &Outline, current: Option<PageId>, kind: &KindKey) -> CreatePage {
    let (parent, after) = spot(outline, current, kind);
    CreatePage {
        kind: kind.clone(),
        title: String::new(),
        parent,
        after,
    }
}

fn spot(
    outline: &Outline,
    current: Option<PageId>,
    kind: &KindKey,
) -> (Option<PageId>, Option<PageId>) {
    let find = |id: &PageId| outline.rows.iter().find(|row| row.page.id == *id);
    let mut around: Vec<&Row> = Vec::new();
    if let Some(open) = current.as_ref().and_then(find) {
        around.push(open);
        around.extend(open.ancestors.iter().rev().filter_map(find));
    }
    if let Some(same) = around.iter().find(|row| row.page.kind == *kind) {
        return (same.parent, Some(same.page.id));
    }
    let Some(want) = holder(kind.as_str()) else {
        return (None, None);
    };
    if let Some(holder) = around.iter().find(|row| row.page.kind.as_str() == want) {
        return (Some(holder.page.id), None);
    }
    let last = outline
        .rows
        .iter()
        .rev()
        .find(|row| row.page.kind.as_str() == want);
    let parent = last
        .map(|row| row.page.id)
        .or_else(|| outline.book.as_ref().map(|book| book.id));
    (parent, None)
}

#[cfg(test)]
mod tests;
