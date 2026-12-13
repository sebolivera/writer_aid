//! `page.peek`: what a link's peek card shows about a page. Read-only.

use wa_api::{ApiError, PagePeek};
use wa_domain::{FieldValue, Page, PageId};

use crate::backlinks;
use crate::state::State;
use crate::text::{head, replace_links};

/// Sheet fields read as a summary when the page has no synopsis, in this order.
const SUMMARY_FIELDS: [&str; 2] = ["summary", "description"];
/// Lines of text an excerpt takes.
const LINES: usize = 2;
/// Longest summary or excerpt, in characters.
const MAX: usize = 220;

/// The peek card of page `id`, trashed or not; `NotFound` when there is no such page.
pub(crate) fn peek(state: &State, id: PageId) -> Result<PagePeek, ApiError> {
    let page = state.page(id)?;
    let summary = summary(page);
    let excerpt = if summary.is_empty() {
        excerpt(state, &page.body)
    } else {
        String::new()
    };
    Ok(PagePeek {
        id,
        title: page.meta.title.clone(),
        kind: page.meta.kind.clone(),
        trashed: page.meta.trashed.is_some(),
        summary,
        excerpt,
    })
}

/// The synopsis, else the first non-empty summary field.
fn summary(page: &Page) -> String {
    let synopsis = page.meta.synopsis.trim();
    if !synopsis.is_empty() {
        return head(synopsis, MAX);
    }
    SUMMARY_FIELDS
        .iter()
        .find_map(|key| {
            let (_, value) = page
                .meta
                .fields
                .iter()
                .find(|(at, _)| at.as_str() == *key)?;
            let FieldValue::Text(text) = value else {
                return None;
            };
            let text = text.trim();
            (!text.is_empty()).then(|| head(text, MAX))
        })
        .unwrap_or_default()
}

/// The first lines of prose: headings, rules and comments skipped, markup and links as words.
pub(crate) fn excerpt(state: &State, body: &str) -> String {
    let lines: Vec<String> = body
        .lines()
        .map(|line| prose(state, line))
        .filter(|line| !line.is_empty())
        .take(LINES)
        .collect();
    head(&lines.join(" "), MAX)
}

/// One line as plain words; empty for a heading, a rule or a line of markup only.
fn prose(state: &State, line: &str) -> String {
    let trimmed = line.trim();
    let rule = trimmed.len() >= 3
        && ['-', '*', '_']
            .iter()
            .any(|&mark| trimmed.chars().all(|c| c == mark || c == ' '));
    if trimmed.starts_with('#') || rule {
        return String::new();
    }
    let shown = replace_links(trimmed, |link| backlinks::visible(state, link));
    let bare = without_comments(&shown);
    let start = bare.trim_start_matches(['>', '-', '*', '+', ' ']);
    start
        .replace(['*', '`'], "")
        .replace("~~", "")
        .trim()
        .to_owned()
}

/// `text` without `%%comments%%`; an unclosed one runs to the end.
fn without_comments(text: &str) -> String {
    text.split("%%").step_by(2).collect()
}
