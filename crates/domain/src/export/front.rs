//! One exported page: YAML front matter, then the body with id links turned into Obsidian links.

use std::collections::BTreeMap;

use super::data::{self, PageData};
use super::paths::Place;
use super::yaml::{json, list, quote, quote_all, scalar, time};
use crate::ids::PageId;
use crate::kind::TemplateSpec;
use crate::links::{LinkTarget, find_links};
use crate::page::{FieldValue, Page, PageMeta, Status};
use crate::slug::FieldKey;

/// Keys the export writes for a page or a snapshot; a sheet field with one of these keys, or
/// one starting with [`FIELD_PREFIX`], is written with that prefix, so no two keys meet.
const RESERVED: [&str; 15] = [
    "title",
    "kind",
    "status",
    "synopsis",
    "tags",
    "aliases",
    "id",
    "parent",
    "rank",
    "created",
    "updated",
    data::KEY,
    super::snapshots::OF_KEY,
    "label",
    "taken",
];
/// Prefix of a sheet field whose key the export already uses.
const FIELD_PREFIX: &str = "field-";

/// Turns page ids into Obsidian links to exported files.
pub(super) struct Links<'a> {
    pages: &'a BTreeMap<PageId, Page>,
    places: &'a BTreeMap<PageId, Place>,
}

impl<'a> Links<'a> {
    /// Links over every page (for titles) and the exported ones (for file names).
    pub(super) const fn new(
        pages: &'a BTreeMap<PageId, Page>,
        places: &'a BTreeMap<PageId, Place>,
    ) -> Self {
        Self { pages, places }
    }

    /// `[[stem]]` or `[[stem|shown]]` for an exported page; `shown` defaults to its title.
    fn link(&self, id: PageId, shown: Option<&str>) -> Option<String> {
        let place = self.places.get(&id)?;
        let shown = clean(shown.or_else(|| self.title(id)).unwrap_or_default());
        Some(if shown.is_empty() || shown == place.stem {
            format!("[[{}]]", place.stem)
        } else {
            format!("[[{}|{shown}]]", place.stem)
        })
    }

    /// A body link to `id`: an Obsidian link, else the label or the title as plain text.
    fn body_link(&self, id: PageId, label: Option<&str>) -> String {
        self.link(id, label).unwrap_or_else(|| {
            label
                .or_else(|| self.title(id))
                .unwrap_or_default()
                .to_owned()
        })
    }

    /// A link field value: an Obsidian link, else the plain title; `None` for unknown pages.
    fn value(&self, id: PageId) -> Option<String> {
        self.link(id, None)
            .or_else(|| self.title(id).map(str::to_owned))
    }

    fn title(&self, id: PageId) -> Option<&'a str> {
        self.pages.get(&id).map(|page| page.meta.title.as_str())
    }
}

/// The Markdown file for `page`: front matter (sheet fields in `spec` order), then the body.
pub(super) fn render(page: &Page, spec: Option<&TemplateSpec>, links: &Links<'_>) -> String {
    let meta = &page.meta;
    let mut out = String::from("---\n");
    scalar(&mut out, "title", &quote(&meta.title));
    scalar(&mut out, "kind", &quote(meta.kind.as_str()));
    if let Some(status) = meta.status {
        scalar(&mut out, "status", &quote(status_name(status)));
    }
    if !meta.synopsis.is_empty() {
        scalar(&mut out, "synopsis", &quote(&meta.synopsis));
    }
    list(&mut out, "tags", &quote_all(&meta.tags));
    list(&mut out, "aliases", &quote_all(&meta.aliases));
    for (key, value) in sheet(meta, spec) {
        field(&mut out, &key, value, links);
    }
    identity(&mut out, page);
    out.push_str("---\n");
    out.push_str(&rewrite(&page.body, links));
    out
}

/// The keys an import needs to rebuild the page exactly.
fn identity(out: &mut String, page: &Page) {
    let meta = &page.meta;
    scalar(out, "id", &quote(&page.id.to_string()));
    if let Some(parent) = meta.parent {
        scalar(out, "parent", &quote(&parent.to_string()));
    }
    scalar(out, "rank", &quote(meta.rank.as_str()));
    time(out, "created", meta.created);
    time(out, "updated", meta.updated);
    let stored = PageData {
        fields: meta.fields.clone(),
        template: meta.template.clone(),
        meta: data::later_keys(meta),
        page: page.extra.clone(),
    };
    if !stored.is_empty() {
        json(out, data::KEY, &stored);
    }
}

/// Sheet fields in template order (unknown keys last), keyed for the front matter.
fn sheet<'m>(meta: &'m PageMeta, spec: Option<&TemplateSpec>) -> Vec<(String, &'m FieldValue)> {
    let order: Vec<&FieldKey> = spec.map_or_else(Vec::new, |spec| {
        spec.fields.iter().map(|field| &field.key).collect()
    });
    let mut fields: Vec<(&FieldKey, &FieldValue)> = meta.fields.iter().collect();
    fields.sort_by_key(|(key, _)| {
        order
            .iter()
            .position(|known| known == key)
            .unwrap_or(order.len())
    });
    fields
        .into_iter()
        .map(|(key, value)| match key.as_str() {
            taken if RESERVED.contains(&taken) || taken.starts_with(FIELD_PREFIX) => {
                (format!("{FIELD_PREFIX}{taken}"), value)
            },
            plain => (plain.to_owned(), value),
        })
        .collect()
}

fn field(out: &mut String, key: &str, value: &FieldValue, links: &Links<'_>) {
    match value {
        FieldValue::Text(text) | FieldValue::Choice(text) => scalar(out, key, &quote(text)),
        FieldValue::Number(number) => scalar(out, key, &number.to_string()),
        FieldValue::Link(id) => {
            if let Some(text) = links.value(*id) {
                scalar(out, key, &quote(&text));
            }
        },
        FieldValue::Links(ids) => {
            let texts: Vec<String> = ids
                .iter()
                .filter_map(|id| links.value(*id))
                .map(|text| quote(&text))
                .collect();
            list(out, key, &texts);
        },
    }
}

/// `body` with id links replaced; title links, comments and all other text unchanged.
pub(super) fn rewrite(body: &str, links: &Links<'_>) -> String {
    let mut out = String::with_capacity(body.len());
    let mut from = 0;
    for link in find_links(body) {
        if let LinkTarget::Page(id) = link.target {
            out.push_str(body.get(from..link.start).unwrap_or_default());
            out.push_str(&links.body_link(id, link.label.as_deref()));
            from = link.end;
        }
    }
    out.push_str(body.get(from..).unwrap_or_default());
    out
}

/// Link text without the characters that would end an Obsidian link.
pub(crate) fn clean(text: &str) -> String {
    let kept: String = text
        .chars()
        .filter(|c| !matches!(c, '[' | ']' | '|') && !c.is_control())
        .collect();
    kept.trim().to_owned()
}

const fn status_name(status: Status) -> &'static str {
    match status {
        Status::Idea => "idea",
        Status::Draft => "draft",
        Status::Revised => "revised",
        Status::Final => "final",
    }
}
