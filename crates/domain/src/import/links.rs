//! Obsidian links `[[name]]` and `[[name|text]]` back into id links, and ids to new ids.

use std::collections::BTreeMap;

use crate::export::link_text;
use crate::ids::PageId;
use crate::links::link_markup;
use crate::page::{FieldValue, PageMeta};
use crate::slug::FieldKey;

/// Where links point: file names (exact, then ignoring case) to new ids and titles.
pub(super) struct Targets {
    exact: BTreeMap<String, (PageId, String)>,
    folded: BTreeMap<String, (PageId, String)>,
    ids: BTreeMap<PageId, PageId>,
}

impl Targets {
    /// Targets from `(file name, old id, new id, title)` of every imported page.
    pub(super) fn new<'a>(pages: impl Iterator<Item = (&'a str, PageId, PageId, &'a str)>) -> Self {
        let mut targets = Self {
            exact: BTreeMap::new(),
            folded: BTreeMap::new(),
            ids: BTreeMap::new(),
        };
        for (stem, old, new, title) in pages {
            let target = (new, title.to_owned());
            targets.exact.insert(stem.to_owned(), target.clone());
            targets.folded.entry(stem.to_lowercase()).or_insert(target);
            targets.ids.insert(old, new);
        }
        targets
    }

    /// The new id of a page that had `old`.
    pub(super) fn id(&self, old: PageId) -> Option<PageId> {
        self.ids.get(&old).copied()
    }

    /// `body` with each link to an imported file's name turned into an id link; a text
    /// equal to the target's title is dropped, so the link follows renames again.
    pub(super) fn body(&self, body: &str) -> String {
        let mut out = String::with_capacity(body.len());
        let mut rest = body;
        while let Some(start) = rest.find("[[") {
            let (before, from) = rest.split_at(start);
            out.push_str(before);
            let inner = from.get(2..).unwrap_or_default();
            let end = inner.find(['[', ']', '\n', '\r']);
            let link = end
                .filter(|&at| inner.get(at..).is_some_and(|tail| tail.starts_with("]]")))
                .and_then(|at| Some((at, self.link(inner.get(..at)?)?)));
            if let Some((at, markup)) = link {
                out.push_str(&markup);
                rest = inner.get(at + 2..).unwrap_or_default();
            } else {
                out.push('[');
                rest = from.get(1..).unwrap_or_default();
            }
        }
        out.push_str(rest);
        out
    }

    /// Sheet values with links to new ids; links to pages not imported keep their id.
    pub(super) fn fields(
        &self,
        fields: BTreeMap<FieldKey, FieldValue>,
    ) -> BTreeMap<FieldKey, FieldValue> {
        let moved = |id: PageId| self.id(id).unwrap_or(id);
        let kept = fields.into_iter().map(|(key, value)| {
            let value = match value {
                FieldValue::Link(id) => FieldValue::Link(moved(id)),
                FieldValue::Links(ids) => FieldValue::Links(ids.into_iter().map(moved).collect()),
                other @ (FieldValue::Text(_) | FieldValue::Number(_) | FieldValue::Choice(_)) => {
                    other
                },
            };
            (key, value)
        });
        kept.collect()
    }

    /// Metadata with its parent and sheet links moved to new ids (a parent not imported is dropped).
    pub(super) fn meta(&self, mut meta: PageMeta) -> PageMeta {
        meta.parent = meta.parent.and_then(|old| self.id(old));
        meta.fields = self.fields(core::mem::take(&mut meta.fields));
        meta
    }

    /// The id link for the inside of `[[…]]`, if it names an imported file.
    fn link(&self, inner: &str) -> Option<String> {
        let (name, text) = match inner.split_once('|') {
            Some((name, text)) => (name.trim(), Some(text.trim())),
            None => (inner.trim(), None),
        };
        let (id, title) = self
            .exact
            .get(name)
            .or_else(|| self.folded.get(&name.to_lowercase()))?;
        let text = text.filter(|text| !text.is_empty() && *text != link_text(title));
        Some(link_markup(*id, text))
    }
}

#[cfg(test)]
mod tests {
    use super::Targets;
    use crate::ids::PageId;

    #[test]
    fn names_become_id_links() {
        let (old, new) = (PageId::from_bytes([1; 16]), PageId::from_bytes([2; 16]));
        let targets = Targets::new([("@Mira Vos", old, new, "@Mira? Vos")].into_iter());
        let body = "[[@Mira Vos]], [[@mira vos|her]], [[@Mira Vos|@Mira Vos]] [[@Mira Vos|@Mira? Vos]] \
            [[Other]] [x] [[ broken\n]] é[[";
        let want = format!(
            "[[@{new}]], [[@{new}|her]], [[@{new}|@Mira Vos]] [[@{new}]] [[Other]] [x] [[ broken\n]] é[["
        );
        assert_eq!(
            targets.body(body),
            want,
            "links by file name, rest unchanged"
        );
        assert_eq!(targets.id(old), Some(new), "ids follow");
    }
}
