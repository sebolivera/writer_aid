//! Data derived from pages, updated on every change: words, links, titles and kinds.

use std::collections::{BTreeMap, BTreeSet};

use wa_api::TitleEntry;
use wa_domain::{
    FieldValue, KindKey, LinkTarget, Page, PageId, count_words, find_links, is_hidden_kind,
};

use crate::text::{fold, title_key};

/// Preference among templates of one kind, as in `template_for`: live first, then by id.
type TemplateKey = (bool, PageId);

/// What one page links to: ids (body id links and link fields) and folded title-link names.
#[derive(Default)]
struct Outgoing {
    ids: BTreeSet<PageId>,
    names: BTreeSet<String>,
}

/// Indexes kept in step with the pages.
#[derive(Default)]
pub(crate) struct Derived {
    words: BTreeMap<PageId, u32>,
    links: BTreeMap<PageId, Outgoing>,
    by_id: BTreeMap<PageId, BTreeSet<PageId>>,
    by_name: BTreeMap<String, BTreeSet<PageId>>,
    titles: BTreeMap<(String, PageId), TitleEntry>,
    templates: BTreeMap<KindKey, BTreeSet<TemplateKey>>,
}

impl Derived {
    /// Adds what `page` contributes.
    pub(crate) fn insert(&mut self, page: &Page) {
        if is_hidden_kind(&page.meta.kind) {
            return;
        }
        self.words.insert(page.id, count_words(&page.body));
        let out = outgoing(page);
        for target in &out.ids {
            self.by_id.entry(*target).or_default().insert(page.id);
        }
        for name in &out.names {
            self.by_name
                .entry(name.clone())
                .or_default()
                .insert(page.id);
        }
        self.links.insert(page.id, out);
        if page.meta.trashed.is_none() {
            self.titles.insert(title_key(page), entry(page));
        }
        if let Some(spec) = &page.meta.template {
            let kinds = self.templates.entry(spec.kind.clone()).or_default();
            kinds.insert(template_key(page));
        }
    }

    /// Removes what `page` contributed; `page` must be the version that was inserted.
    pub(crate) fn remove(&mut self, page: &Page) {
        if is_hidden_kind(&page.meta.kind) {
            return;
        }
        self.words.remove(&page.id);
        if let Some(out) = self.links.remove(&page.id) {
            for target in &out.ids {
                unlink(&mut self.by_id, target, &page.id);
            }
            for name in &out.names {
                unlink(&mut self.by_name, name, &page.id);
            }
        }
        self.titles.remove(&title_key(page));
        if let Some(spec) = &page.meta.template {
            unlink(&mut self.templates, &spec.kind, &template_key(page));
        }
    }

    /// Word count of a page's body.
    pub(crate) fn words(&self, id: PageId) -> u32 {
        self.words.get(&id).copied().unwrap_or(0)
    }

    /// Pages linking to `target` by id, or by one of its folded `names`.
    pub(crate) fn sources(&self, target: PageId, names: &BTreeSet<String>) -> BTreeSet<PageId> {
        let mut found = self.by_id.get(&target).cloned().unwrap_or_default();
        for name in names {
            if let Some(sources) = self.by_name.get(name) {
                found.extend(sources.iter().copied());
            }
        }
        found
    }

    /// Titles of every page not in the trash, in title order.
    pub(crate) fn titles(&self) -> impl Iterator<Item = &TitleEntry> {
        self.titles.values()
    }

    /// The template page defining `kind`.
    pub(crate) fn template(&self, kind: &KindKey) -> Option<PageId> {
        let best = self.templates.get(kind)?.first()?;
        Some(best.1)
    }

    /// Every kind some template defines.
    pub(crate) fn template_kinds(&self) -> impl Iterator<Item = &KindKey> {
        self.templates.keys()
    }
}

fn outgoing(page: &Page) -> Outgoing {
    let mut out = Outgoing::default();
    for link in find_links(&page.body) {
        match link.target {
            LinkTarget::Page(id) => {
                out.ids.insert(id);
            },
            LinkTarget::Title(title) => {
                out.names.insert(fold(&title));
            },
        }
    }
    for value in page.meta.fields.values() {
        match value {
            FieldValue::Link(id) => {
                out.ids.insert(*id);
            },
            FieldValue::Links(ids) => out.ids.extend(ids.iter().copied()),
            FieldValue::Text(_) | FieldValue::Number(_) | FieldValue::Choice(_) => {},
        }
    }
    out
}

fn entry(page: &Page) -> TitleEntry {
    TitleEntry {
        id: page.id,
        title: page.meta.title.clone(),
        kind: page.meta.kind.clone(),
        aliases: page.meta.aliases.clone(),
    }
}

const fn template_key(page: &Page) -> TemplateKey {
    (page.meta.trashed.is_some(), page.id)
}

fn unlink<K: Ord, V: Ord>(map: &mut BTreeMap<K, BTreeSet<V>>, key: &K, value: &V) {
    if let Some(values) = map.get_mut(key) {
        values.remove(value);
        if values.is_empty() {
            map.remove(key);
        }
    }
}
