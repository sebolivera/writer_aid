//! `search.titles`, `search.text` and `loose_ends.list`.

use wa_api::{LooseEndRow, SearchText, SearchTitles, TextHit, TitleHit};
use wa_domain::{Behavior, LooseEndKind, Page, is_hidden_kind};

use crate::state::State;
use crate::text::title_key;
use crate::tree;

/// Fuzzy title and alias matches, best first.
pub(crate) fn titles(state: &State, call: &SearchTitles) -> Vec<TitleHit> {
    state
        .index
        .titles(&call.query, limit(call.limit))
        .into_iter()
        .filter_map(|hit| {
            let page = state.pages.get(&hit.id)?;
            Some(TitleHit {
                page: state.summary(page),
                alias: hit.alias,
                ranges: hit.ranges,
            })
        })
        .collect()
}

/// Full-text matches, best first, optionally limited to some kinds.
pub(crate) fn text(state: &State, call: &SearchText) -> Vec<TextHit> {
    state
        .index
        .text(&call.query, &call.kinds, limit(call.limit))
        .into_iter()
        .filter_map(|hit| {
            let page = state.pages.get(&hit.id)?;
            Some(TextHit {
                page: state.summary(page),
                snippet: hit.snippet,
                ranges: hit.ranges,
            })
        })
        .collect()
}

/// Every TK and comment: manuscript pages in binder order, then bible and note pages by title.
pub(crate) fn loose_ends(state: &State) -> Vec<LooseEndRow> {
    let mut order = Vec::new();
    tree::flatten(&tree::binder(state), &mut order);
    let mut others: Vec<&Page> = state
        .pages
        .values()
        .filter(|page| page.meta.trashed.is_none() && !is_hidden_kind(&page.meta.kind))
        .filter(|page| {
            matches!(
                state.behavior(&page.meta.kind),
                Behavior::Bible | Behavior::Note
            )
        })
        .collect();
    others.sort_by_cached_key(|page| title_key(page));
    order.extend(others.iter().map(|page| page.id));
    order
        .iter()
        .filter_map(|id| state.pages.get(id))
        .flat_map(rows)
        .collect()
}

fn rows(page: &Page) -> Vec<LooseEndRow> {
    wa_domain::loose_ends(&page.body)
        .into_iter()
        .map(|end| LooseEndRow {
            page: page.id,
            title: page.meta.title.clone(),
            is_tk: end.kind == LooseEndKind::Tk,
            text: end.text,
            offset: u32::try_from(end.start).unwrap_or(u32::MAX),
        })
        .collect()
}

fn limit(count: u32) -> usize {
    usize::try_from(count).unwrap_or(usize::MAX)
}
