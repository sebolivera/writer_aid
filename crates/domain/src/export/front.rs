//! One exported page: YAML front matter, then the body with id links turned into Obsidian links.

use std::collections::BTreeMap;

use super::paths::Place;
use crate::ids::PageId;
use crate::kind::TemplateSpec;
use crate::links::{LinkTarget, find_links};
use crate::page::{FieldValue, Page, PageMeta, Status};
use crate::slug::FieldKey;

/// Keys the page itself fills; a sheet field with one of these keys gets a `field-` prefix.
const RESERVED: [&str; 6] = ["title", "kind", "status", "synopsis", "tags", "aliases"];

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
    out.push_str("---\n");
    out.push_str(&rewrite(&page.body, links));
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out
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
            reserved if RESERVED.contains(&reserved) => (format!("field-{reserved}"), value),
            plain => (plain.to_owned(), value),
        })
        .collect()
}

fn quote_all(items: &[String]) -> Vec<String> {
    items.iter().map(|item| quote(item)).collect()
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

fn scalar(out: &mut String, key: &str, value: &str) {
    out.extend([key, ": ", value, "\n"]);
}

fn list(out: &mut String, key: &str, items: &[String]) {
    if !items.is_empty() {
        out.extend([key, ":\n"]);
        for item in items {
            out.extend(["  - ", item.as_str(), "\n"]);
        }
    }
}

/// `body` with id links replaced; title links, comments and all other text unchanged.
fn rewrite(body: &str, links: &Links<'_>) -> String {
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
fn clean(text: &str) -> String {
    let kept: String = text
        .chars()
        .filter(|c| !matches!(c, '[' | ']' | '|') && !c.is_control())
        .collect();
    kept.trim().to_owned()
}

/// `text` as a double-quoted scalar using only escapes valid in both JSON and YAML.
fn quote(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{2028}' | '\u{2029}' | '\u{FEFF}' | '\u{FFFE}' | '\u{FFFF}' => escape(&mut out, c),
            other if other.is_control() => escape(&mut out, other),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

/// Writes `c` (a character of the basic plane) as `\\uXXXX`.
fn escape(out: &mut String, c: char) {
    out.push_str("\\u");
    let code = u32::from(c);
    for shift in [12, 8, 4, 0] {
        out.extend(
            char::from_digit((code >> shift) & 0xF, 16).map(|digit| digit.to_ascii_uppercase()),
        );
    }
}

const fn status_name(status: Status) -> &'static str {
    match status {
        Status::Idea => "idea",
        Status::Draft => "draft",
        Status::Revised => "revised",
        Status::Final => "final",
    }
}

#[cfg(test)]
mod tests {
    use super::quote;

    #[test]
    fn quoting_is_json_and_yaml_safe() {
        let text = "Say \"hi\"\\\n\t\u{7F}\u{85}\u{2028}é";
        let quoted = quote(text);
        assert_eq!(
            quoted, r#""Say \"hi\"\\\n\t\u007F\u0085\u2028é""#,
            "escapes"
        );
        assert_eq!(
            serde_json::from_str::<String>(&quoted).unwrap(),
            text,
            "valid JSON string"
        );
    }
}
