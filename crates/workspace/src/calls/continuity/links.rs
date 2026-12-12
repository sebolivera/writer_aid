//! Dangling links: `[[…]]` links to no page, to a page in the trash, or to a conflict copy.

use std::collections::{BTreeMap, BTreeSet};

use wa_api::{Finding, FindingKind, Why};
use wa_domain::{Behavior, Link, LinkTarget, Page, find_links};

use super::{Scan, finding, is_copy, key, offset};
use crate::backlinks::{excerpt, names};
use crate::state::State;
use crate::text::{fold, title_key};

/// Folded titles and aliases → the pages answering to them, trash included.
type Names<'a> = BTreeMap<String, Vec<&'a Page>>;

/// Every link that leads nowhere useful: binder pages first, then the others by title.
pub(super) fn dangling(scan: &Scan<'_>) -> Vec<Finding> {
    let state = scan.state;
    let names = by_name(state);
    let in_binder: BTreeSet<_> = scan.binder.iter().map(|page| page.id).collect();
    let mut others: Vec<&Page> = state
        .pages
        .values()
        .filter(|page| !in_binder.contains(&page.id) && is_source(state, page))
        .collect();
    others.sort_by_cached_key(|page| title_key(page));
    scan.binder
        .iter()
        .copied()
        .filter(|page| is_source(state, page))
        .chain(others)
        .flat_map(|page| in_page(state, &names, page))
        .collect()
}

/// Whether the links of `page` are checked: live, not a copy, not a template.
fn is_source(state: &State, page: &Page) -> bool {
    page.meta.trashed.is_none()
        && !is_copy(page)
        && state.behavior(&page.meta.kind) != Behavior::Template
}

fn by_name(state: &State) -> Names<'_> {
    let mut found = Names::new();
    for page in state.pages.values() {
        for name in names(page) {
            found.entry(name).or_default().push(page);
        }
    }
    found
}

fn in_page(state: &State, names: &Names<'_>, page: &Page) -> Vec<Finding> {
    let body = page.body.as_str();
    find_links(body)
        .into_iter()
        .filter_map(|link| {
            let (why, target) = problem(state, names, &link)?;
            let mut found = finding(
                state,
                FindingKind::DanglingLink,
                page,
                format!("{}:{}", key("link", &[page.id]), link.start),
            );
            found.at = Some(offset(link.start));
            found.why = Some(why);
            found.other = target.map(|target| state.summary(target));
            found.name = written(&link);
            found.excerpt = Some(excerpt(state, body, link.start, link.end));
            Some(found)
        })
        .collect()
}

/// Why `link` leads nowhere useful, and the page it reaches if any; `None` if it is fine.
fn problem<'a>(
    state: &'a State,
    names: &Names<'a>,
    link: &Link,
) -> Option<(Why, Option<&'a Page>)> {
    let reached: Vec<&Page> = match &link.target {
        LinkTarget::Page(id) => state.pages.get(id).into_iter().collect(),
        LinkTarget::Title(title) => names.get(&fold(title)).cloned().unwrap_or_default(),
    };
    let live = |page: &&&Page| page.meta.trashed.is_none();
    if reached.iter().filter(live).any(|page| !is_copy(page)) {
        return None;
    }
    if let Some(copy) = reached.iter().find(live) {
        return Some((Why::ConflictCopy, Some(copy)));
    }
    match reached.first() {
        Some(trashed) => Some((Why::Trashed, Some(trashed))),
        None => Some((Why::NoPage, None)),
    }
}

/// The target as written in a title link, else the label; empty for a bare id link.
fn written(link: &Link) -> String {
    match (&link.target, &link.label) {
        (LinkTarget::Title(title), _) => title.trim().to_owned(),
        (LinkTarget::Page(_), Some(label)) => label.clone(),
        (LinkTarget::Page(_), None) => String::new(),
    }
}
