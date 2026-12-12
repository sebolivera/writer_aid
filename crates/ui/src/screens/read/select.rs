//! The writer's selection in the reading view, as a byte range of one page's body.
//!
//! Every shown piece carries `data-at` and `data-len` (its bytes in the body); a link is
//! one piece, taken whole. Each page sits in an element with `data-page`.

use leptos::prelude::window;
use wa_domain::PageId;
use wasm_bindgen::JsCast as _;
use web_sys::{Element, Node};

/// A selected passage.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Selected {
    /// Its page.
    pub page: PageId,
    /// Where it starts in the body, in bytes.
    pub from: u32,
    /// Where it ends.
    pub to: u32,
}

/// The selection inside `root`, if it is not empty and lies within one page.
pub fn selected(root: &Element) -> Option<Selected> {
    let selection = window().get_selection().ok()??;
    if selection.is_collapsed() || selection.range_count() == 0 {
        return None;
    }
    let range = selection.get_range_at(0).ok()?;
    let start_node = range.start_container().ok()?;
    let end_node = range.end_container().ok()?;
    if !root.contains(Some(&start_node)) || !root.contains(Some(&end_node)) {
        return None;
    }
    let (page, from) = point(&start_node, range.start_offset().ok()?, false)?;
    let (other, to) = point(&end_node, range.end_offset().ok()?, true)?;
    (page == other && from < to).then_some(Selected { page, from, to })
}

/// Whether nothing is selected.
pub fn is_empty() -> bool {
    window()
        .get_selection()
        .ok()
        .flatten()
        .is_none_or(|selection| selection.is_collapsed())
}

/// Clears the selection.
pub fn clear() {
    if let Ok(Some(selection)) = window().get_selection() {
        let _cleared = selection.remove_all_ranges();
    }
}

/// The page and byte offset of a DOM point; `end` says whether it closes the range.
fn point(node: &Node, offset: u32, end: bool) -> Option<(PageId, u32)> {
    if node.node_type() == Node::TEXT_NODE {
        let piece = node.parent_element()?.closest("[data-at]").ok()??;
        let text = node.text_content().unwrap_or_default();
        return within(&piece, &text, offset, end);
    }
    let element: &Element = node.dyn_ref()?;
    let children = element.child_nodes();
    let piece = if end {
        let before = children.item(offset.checked_sub(1)?)?;
        last_piece(&before)?
    } else {
        first_piece(&children.item(offset)?)?
    };
    let (at, len) = bytes(&piece)?;
    Some((page_of(&piece)?, if end { at + len } else { at }))
}

/// The byte offset of `offset` UTF-16 units into the text of `piece`.
fn within(piece: &Element, text: &str, offset: u32, end: bool) -> Option<(PageId, u32)> {
    let (at, len) = bytes(piece)?;
    let page = page_of(piece)?;
    if piece.has_attribute("data-atomic") {
        let after = end && offset > 0
            || !end && usize::try_from(offset).unwrap_or(usize::MAX) >= text.encode_utf16().count();
        return Some((page, if after { at + len } else { at }));
    }
    let mut units = 0_u32;
    let mut inside = 0_u32;
    for ch in text.chars() {
        if units >= offset {
            break;
        }
        units += u32::try_from(ch.len_utf16()).ok()?;
        inside += u32::try_from(ch.len_utf8()).ok()?;
    }
    Some((page, at + inside.min(len)))
}

fn bytes(piece: &Element) -> Option<(u32, u32)> {
    let at = piece.get_attribute("data-at")?.parse().ok()?;
    let len = piece.get_attribute("data-len")?.parse().ok()?;
    Some((at, len))
}

fn page_of(piece: &Element) -> Option<PageId> {
    piece
        .closest("[data-page]")
        .ok()??
        .get_attribute("data-page")?
        .parse()
        .ok()
}

fn as_element(node: &Node) -> Option<Element> {
    node.dyn_ref::<Element>().cloned()
}

fn first_piece(node: &Node) -> Option<Element> {
    let element = as_element(node)?;
    if element.has_attribute("data-at") {
        return Some(element);
    }
    element.query_selector("[data-at]").ok()?
}

fn last_piece(node: &Node) -> Option<Element> {
    let element = as_element(node)?;
    if element.has_attribute("data-at") {
        return Some(element);
    }
    let all = element.query_selector_all("[data-at]").ok()?;
    all.item(all.length().checked_sub(1)?)?.dyn_into().ok()
}
