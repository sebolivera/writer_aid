//! What wiki cards and rows say about a page: whether it matches the search, its first
//! filled fields ("Protagonist · Gullmere Archive"), and the start of its text.

use std::collections::BTreeMap;

use wa_api::TitleEntry;
use wa_domain::{FieldKey, FieldValue, LinkTarget, TemplateSpec, find_links, strip_comments};

/// How long a card's snippet may get, in characters.
const SNIPPET: usize = 160;

/// Whether `query` (any case) is in the title or one of the aliases; an empty query matches.
pub fn matches(title: &str, aliases: &[String], query: &str) -> bool {
    let needle = query.trim().to_lowercase();
    needle.is_empty()
        || title.to_lowercase().contains(&needle)
        || aliases
            .iter()
            .any(|alias| alias.to_lowercase().contains(&needle))
}

/// The title of page `id`, from the shared list.
fn title_of(titles: &[TitleEntry], id: wa_domain::PageId) -> Option<String> {
    titles
        .iter()
        .find(|entry| entry.id == id)
        .map(|entry| entry.title.clone())
}

/// A field value as words; links show their pages' titles.
fn shown(value: &FieldValue, titles: &[TitleEntry]) -> Option<String> {
    let text = match value {
        FieldValue::Text(text) | FieldValue::Choice(text) => text.trim().to_owned(),
        FieldValue::Number(number) => number.to_string(),
        FieldValue::Link(id) => title_of(titles, *id)?,
        FieldValue::Links(ids) => {
            let names: Vec<String> = ids.iter().filter_map(|id| title_of(titles, *id)).collect();
            names.join(", ")
        },
    };
    (!text.is_empty()).then_some(text)
}

/// The first two filled fields that read as words (numbers are left out), in the template's
/// order, joined by " · ".
pub fn facts(
    spec: &TemplateSpec,
    fields: &BTreeMap<FieldKey, FieldValue>,
    titles: &[TitleEntry],
) -> String {
    spec.fields
        .iter()
        .filter_map(|def| fields.get(&def.key))
        .filter(|value| !matches!(value, FieldValue::Number(_)))
        .filter_map(|value| shown(value, titles))
        .take(2)
        .collect::<Vec<_>>()
        .join(" · ")
}

/// The first lines of text of a body, without headings, comments or link markup.
pub fn snippet(body: &str, titles: &[TitleEntry]) -> String {
    let plain = strip_comments(body);
    let text: Vec<String> = plain
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| unlink(line, titles).replace(['*', '_'], ""))
        .map(|line| line.trim_start_matches(['-', '>', ' ']).to_owned())
        .collect();
    shorten(&text.join(" "))
}

/// A line with its `[[links]]` shown as their labels or titles.
fn unlink(line: &str, titles: &[TitleEntry]) -> String {
    let mut out = String::with_capacity(line.len());
    let mut from = 0;
    for link in find_links(line) {
        out.push_str(line.get(from..link.start).unwrap_or_default());
        let name = link.label.clone().or_else(|| match &link.target {
            LinkTarget::Page(id) => title_of(titles, *id),
            LinkTarget::Title(title) => Some(title.clone()),
        });
        out.push_str(&name.unwrap_or_default());
        from = link.end;
    }
    out.push_str(line.get(from..).unwrap_or_default());
    out
}

/// At most [`SNIPPET`] characters, cut at a word, with an ellipsis when cut.
fn shorten(text: &str) -> String {
    if text.chars().count() <= SNIPPET {
        return text.to_owned();
    }
    let cut: String = text.chars().take(SNIPPET).collect();
    let words = cut
        .rsplit_once(' ')
        .map_or(cut.as_str(), |(head, _tail)| head);
    format!("{}…", words.trim_end_matches([',', ';', ':', '.', ' ']))
}

#[cfg(test)]
mod tests {
    use wa_api::TitleEntry;
    use wa_domain::{KindKey, PageId};

    use super::{matches, snippet};

    #[test]
    fn search_reads_titles_and_aliases() {
        let aliases = vec!["the new girl".to_owned()];
        assert!(matches("Iris Vantongeren", &aliases, "IRIS"), "title");
        assert!(matches("Iris Vantongeren", &aliases, "new"), "alias");
        assert!(!matches("Iris Vantongeren", &aliases, "maren"), "neither");
        assert!(matches("Iris", &[], "  "), "empty query");
    }

    #[test]
    fn snippets_skip_markup() {
        let id = PageId::from_bytes([7; 16]);
        let titles = vec![TitleEntry {
            id,
            title: "Maren".to_owned(),
            kind: KindKey::new("character").unwrap(),
            aliases: Vec::new(),
        }];
        let body = format!(
            "## Appearance\nTall, *grey* cardigan. %%note%%Friend of [[@{id}]].\n\n## Voice\n"
        );
        assert_eq!(
            snippet(&body, &titles),
            "Tall, grey cardigan. Friend of Maren.",
            "plain"
        );
        let long = "word ".repeat(60);
        let cut = snippet(&long, &[]);
        assert!(cut.ends_with('…') && cut.chars().count() <= 161, "{cut}");
    }
}
