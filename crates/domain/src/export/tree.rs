//! The live part of a vault as a tree, with each kind's template resolved.

use std::collections::{BTreeMap, BTreeSet};

use super::manifest::ExportScope;
use crate::ids::PageId;
use crate::kind::{Behavior, TemplateSpec, builtin};
use crate::page::Page;
use crate::slug::KindKey;

/// Manuscript kinds assumed when a kind has no template page.
const MANUSCRIPT_KINDS: [&str; 4] = [
    builtin::BOOK,
    builtin::PART,
    builtin::CHAPTER,
    builtin::SCENE,
];

/// Live pages (not trashed, no trashed ancestor), their children and kind templates.
pub(super) struct Vault<'a> {
    pages: &'a BTreeMap<PageId, Page>,
    live: BTreeSet<PageId>,
    children: BTreeMap<PageId, Vec<&'a Page>>,
    templates: BTreeMap<&'a KindKey, &'a Page>,
}

impl<'a> Vault<'a> {
    /// Indexes `pages`; siblings are sorted by rank, then id.
    pub(super) fn new(pages: &'a BTreeMap<PageId, Page>) -> Self {
        Self::scoped(pages, &ExportScope::Vault)
    }

    /// Like [`Vault::new`], keeping only the live pages `scope` covers; templates still
    /// come from every page.
    pub(super) fn scoped(pages: &'a BTreeMap<PageId, Page>, scope: &ExportScope) -> Self {
        let live: BTreeSet<PageId> = pages
            .values()
            .filter(|page| is_live(page, pages))
            .map(|page| page.id)
            .collect();
        let live = narrow(live, pages, scope);
        let mut children: BTreeMap<PageId, Vec<&'a Page>> = BTreeMap::new();
        for page in pages.values().filter(|page| live.contains(&page.id)) {
            if let Some(parent) = page.meta.parent {
                children.entry(parent).or_default().push(page);
            }
        }
        for siblings in children.values_mut() {
            siblings.sort_by_key(|&page| (&page.meta.rank, page.id));
        }
        let mut templates: BTreeMap<&'a KindKey, &'a Page> = BTreeMap::new();
        for page in pages.values() {
            if let Some(spec) = &page.meta.template {
                let chosen = templates.entry(&spec.kind).or_insert(page);
                if chosen.meta.trashed.is_some() && page.meta.trashed.is_none() {
                    *chosen = page;
                }
            }
        }
        Self {
            pages,
            live,
            children,
            templates,
        }
    }

    /// Live pages, by id.
    pub(super) fn live_pages(&self) -> impl Iterator<Item = &'a Page> + '_ {
        self.pages
            .values()
            .filter(|page| self.live.contains(&page.id))
    }

    /// The live page `id`, if any.
    pub(super) fn live_page(&self, id: PageId) -> Option<&'a Page> {
        self.pages
            .get(&id)
            .filter(|page| self.live.contains(&page.id))
    }

    /// The definition of the kind of `page`, if a template page defines it.
    pub(super) fn spec(&self, page: &Page) -> Option<&'a TemplateSpec> {
        self.templates.get(&page.meta.kind)?.meta.template.as_ref()
    }

    /// Whether `page` is prose in the binder; template pages never are.
    pub(super) fn is_manuscript(&self, page: &Page) -> bool {
        page.meta.template.is_none()
            && self.spec(page).map_or_else(
                || MANUSCRIPT_KINDS.contains(&page.meta.kind.as_str()),
                |spec| spec.behavior == Behavior::Manuscript,
            )
    }

    /// Live manuscript children of `id`, in binder order.
    pub(super) fn manuscript_children(&self, id: PageId) -> Vec<&'a Page> {
        self.children.get(&id).map_or_else(Vec::new, |siblings| {
            siblings
                .iter()
                .copied()
                .filter(|page| self.is_manuscript(page))
                .collect()
        })
    }

    /// Live manuscript pages whose parent is not a live manuscript page, in binder order.
    pub(super) fn manuscript_roots(&self) -> Vec<&'a Page> {
        let mut roots: Vec<&'a Page> = self
            .live_pages()
            .filter(|page| self.is_manuscript(page))
            .filter(|page| {
                !page
                    .meta
                    .parent
                    .and_then(|id| self.live_page(id))
                    .is_some_and(|parent| self.is_manuscript(parent))
            })
            .collect();
        roots.sort_by_key(|&page| (&page.meta.rank, page.id));
        roots
    }

    /// Title of the template defining the kind of `page`, if there is one.
    pub(super) fn kind_title(&self, page: &Page) -> Option<&'a str> {
        self.templates
            .get(&page.meta.kind)
            .map(|template| template.meta.title.as_str())
    }
}

/// The pages of `live` that `scope` covers: a subtree follows parents among live pages.
fn narrow(
    live: BTreeSet<PageId>,
    pages: &BTreeMap<PageId, Page>,
    scope: &ExportScope,
) -> BTreeSet<PageId> {
    match scope {
        ExportScope::Vault => live,
        ExportScope::Pages { ids } => ids
            .iter()
            .copied()
            .filter(|page| live.contains(page))
            .collect(),
        ExportScope::Subtree { root } => {
            let mut kept = BTreeSet::new();
            let mut todo: Vec<PageId> = live.contains(root).then_some(*root).into_iter().collect();
            while let Some(top) = todo.pop() {
                if kept.insert(top) {
                    let under = pages.values().filter(|page| page.meta.parent == Some(top));
                    todo.extend(under.map(|page| page.id).filter(|id| live.contains(id)));
                }
            }
            kept
        },
    }
}

/// Whether neither `page` nor any ancestor is in the trash; parent cycles end the walk.
fn is_live(page: &Page, pages: &BTreeMap<PageId, Page>) -> bool {
    let mut current = Some(page);
    for _ in 0..=pages.len() {
        let Some(ancestor) = current else {
            return true;
        };
        if ancestor.meta.trashed.is_some() {
            return false;
        }
        current = ancestor.meta.parent.and_then(|parent| pages.get(&parent));
    }
    true
}
