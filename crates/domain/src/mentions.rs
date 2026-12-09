//! Plain-text mentions: a page's title or alias written as a whole word outside links,
//! and turning such mentions into links.
//!
//! Rules: case as written, except that a name starting in lowercase ("the keeper") also
//! matches with a capital first letter. A possessive (`Iris's`, `Iris’`) or a French
//! elision before the name (`l’Archive`, `d’Iris`) still counts; a name inside a longer
//! word, a hyphenated compound or after any other apostrophe (`O’Neill`) does not.
//! The longest name wins where two overlap.

use crate::ids::PageId;
use crate::links::{Link, find_links, link_markup};

/// Words a French name may be elided onto, lowercase.
pub(crate) const ELISIONS: [&str; 12] = [
    "c", "d", "j", "l", "m", "n", "s", "t", "qu", "jusqu", "lorsqu", "puisqu",
];

/// A name written in a body as plain text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mention {
    /// Byte offset of its first character.
    pub start: usize,
    /// Byte offset just after it; a possessive `'s` stays outside.
    pub end: usize,
    /// Which name it is: an index into the names given.
    pub name: usize,
}

/// Every plain-text mention of one of `names` in `body`, in order, never overlapping and
/// never inside a `[[…]]` link. Blank names are ignored.
pub fn find_mentions(body: &str, names: &[String]) -> Vec<Mention> {
    let links = find_links(body);
    let mut found = Vec::new();
    for (index, name) in names.iter().enumerate() {
        for form in forms(name.trim()) {
            for (start, _) in body.match_indices(form.as_str()) {
                let end = start + form.len();
                if whole_word(body, start, end) && !inside_link(&links, start, end) {
                    found.push(Mention {
                        start,
                        end,
                        name: index,
                    });
                }
            }
        }
    }
    found.sort_by(|a, b| a.start.cmp(&b.start).then(b.end.cmp(&a.end)));
    let mut kept: Vec<Mention> = Vec::with_capacity(found.len());
    for mention in found {
        if kept.last().is_none_or(|last| mention.start >= last.end) {
            kept.push(mention);
        }
    }
    kept
}

/// `body` with each `(start, end)` span turned into a link to `page`, labelled with its text.
///
/// The prose reads the same, and words count the same: a possessive `'s` right after a
/// span goes inside the label. Spans must be in order and not overlap; a span that does
/// not fit is left as it was.
pub fn link_spans(body: &str, spans: &[(usize, usize)], page: PageId) -> String {
    let mut out = String::with_capacity(body.len() + spans.len() * 40);
    let mut from = 0;
    for &(start, end) in spans {
        let end = with_possessive(body, end);
        let (Some(before), Some(text)) = (body.get(from..start), body.get(start..end)) else {
            continue;
        };
        out.push_str(before);
        out.push_str(&link_markup(page, Some(text)));
        from = end;
    }
    out.push_str(body.get(from..).unwrap_or_default());
    out
}

/// `end`, moved past an `'s` or `’s` that ends a word there.
fn with_possessive(body: &str, end: usize) -> usize {
    let rest = body.get(end..).unwrap_or_default();
    ["'s", "’s"]
        .into_iter()
        .find(|mark| {
            rest.starts_with(mark) && open_after(rest.get(mark.len()..).unwrap_or_default())
        })
        .map_or(end, |mark| end + mark.len())
}

/// The spellings of `name` that count: as written, and capitalised if it starts lowercase.
fn forms(name: &str) -> Vec<String> {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return Vec::new();
    };
    let mut forms = vec![name.to_owned()];
    if first.is_lowercase() {
        let capital: String = first.to_uppercase().chain(chars).collect();
        if capital != name {
            forms.push(capital);
        }
    }
    forms
}

/// Whether a character belongs to a word.
pub(crate) fn is_word(c: char) -> bool {
    c.is_alphanumeric()
}

/// Whether `start..end` stands alone as a word in `body`.
fn whole_word(body: &str, start: usize, end: usize) -> bool {
    open_before(body.get(..start).unwrap_or_default())
        && open_after(body.get(end..).unwrap_or_default())
}

fn open_before(text: &str) -> bool {
    let mut chars = text.chars().rev();
    match chars.next() {
        None => true,
        Some('\'' | '’') => {
            let rest = text.trim_end_matches(['\'', '’']);
            let stem = rest
                .get(rest.trim_end_matches(is_word).len()..)
                .unwrap_or_default();
            stem.is_empty() || ELISIONS.contains(&stem.to_lowercase().as_str())
        },
        Some('-') => !chars.next().is_some_and(is_word),
        Some(c) => !is_word(c),
    }
}

fn open_after(text: &str) -> bool {
    let mut chars = text.chars();
    match chars.next() {
        None => true,
        Some('-') => !chars.next().is_some_and(is_word),
        Some(c) => !is_word(c),
    }
}

/// Whether `start..end` overlaps one of `links` (in order, not overlapping).
fn inside_link(links: &[Link], start: usize, end: usize) -> bool {
    let first = links.partition_point(|link| link.end <= start);
    links.get(first).is_some_and(|link| link.start < end)
}

#[cfg(test)]
mod tests;
