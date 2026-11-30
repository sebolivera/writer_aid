//! Small helpers shared by the tool screens (desk, search, inbox): page addresses, kind icons
//! and names, query parameters and highlighted text.

use leptos::either::Either;
use leptos::prelude::{ClassAttribute, CollectView, ElementChild, IntoView, view};
use wa_domain::{PageId, Status, builtin};

use crate::components::{Icon, StatusDot};
use crate::start;

/// The address of a page.
pub fn page_href(id: PageId) -> String {
    format!("/page/{id}")
}

/// The address of a page with the cursor at a byte offset of its body.
pub fn page_at(id: PageId, offset: u32) -> String {
    format!("/page/{id}?at={offset}")
}

/// The icon of a built-in kind; other kinds get the note icon.
pub fn kind_icon(kind: &str) -> &'static str {
    match kind {
        builtin::BOOK => "menu_book",
        builtin::PART => "bookmark",
        builtin::CHAPTER => "article",
        builtin::SCENE => "segment",
        builtin::CHARACTER => "person",
        builtin::PLACE => "location_on",
        builtin::LORE => "auto_stories",
        builtin::CAPTURE => "inbox",
        builtin::TEMPLATE => "dashboard_customize",
        _ => "sticky_note_2",
    }
}

/// A kind as the writer reads it: "Scene", "Character"; other kinds keep their key.
pub fn kind_name(kind: &str) -> String {
    let name = match kind {
        builtin::BOOK => "Book",
        builtin::PART => "Part",
        builtin::CHAPTER => "Chapter",
        builtin::SCENE => "Scene",
        builtin::CHARACTER => "Character",
        builtin::PLACE => "Place",
        builtin::LORE => "Lore",
        builtin::NOTE => "Note",
        builtin::CAPTURE => "Capture",
        builtin::TEMPLATE => "Template",
        other => other,
    };
    name.to_owned()
}

/// Whether a kind belongs to the manuscript (the binder).
pub fn is_manuscript(kind: &str) -> bool {
    [
        builtin::BOOK,
        builtin::PART,
        builtin::CHAPTER,
        builtin::SCENE,
    ]
    .contains(&kind)
}

/// The raw value of `key` in a query string such as `?q=tide&tab=text` (or the sloppy
/// `?q=tide?theme=dark` the screenshots use).
pub fn raw_param<'a>(search: &'a str, key: &str) -> Option<&'a str> {
    start::pairs(search)
        .find(|(name, _value)| *name == key)
        .map(|(_name, value)| value)
}

/// The decoded value of `key` in a query string.
pub fn param(search: &str, key: &str) -> Option<String> {
    let spaced = raw_param(search, key)?.replace('+', " ");
    Some(js_sys::decode_uri_component(&spaced).map_or(spaced, String::from))
}

/// `text` cut at the byte `ranges` into `(piece, highlighted)` parts. Ranges that overlap,
/// run past the end or split a character are skipped.
pub fn pieces(text: &str, ranges: &[(u32, u32)]) -> Vec<(String, bool)> {
    let mut sorted: Vec<(usize, usize)> = ranges
        .iter()
        .filter_map(|(start, end)| {
            Some((usize::try_from(*start).ok()?, usize::try_from(*end).ok()?))
        })
        .collect();
    sorted.sort_unstable();
    let mut parts = Vec::new();
    let mut at = 0;
    for (start, end) in sorted {
        if start < at || start >= end {
            continue;
        }
        let (Some(before), Some(hit)) = (text.get(at..start), text.get(start..end)) else {
            continue;
        };
        if !before.is_empty() {
            parts.push((before.to_owned(), false));
        }
        parts.push((hit.to_owned(), true));
        at = end;
    }
    if let Some(rest) = text.get(at..).filter(|rest| !rest.is_empty()) {
        parts.push((rest.to_owned(), false));
    }
    parts
}

/// `text` with its matched byte `ranges` highlighted.
pub fn marked(text: &str, ranges: &[(u32, u32)]) -> impl IntoView + use<> {
    pieces(text, ranges)
        .into_iter()
        .map(|(piece, hit)| {
            if hit {
                Either::Left(view! { <mark class="wa-hit">{piece}</mark> })
            } else {
                Either::Right(piece)
            }
        })
        .collect_view()
}

/// A page's drafting status, or the icon of its kind when it has none.
pub fn page_mark(status: Option<Status>, kind: &str) -> impl IntoView + use<> {
    let icon = kind_icon(kind);
    match status {
        Some(status) => Either::Left(view! { <StatusDot status=status /> }),
        None => Either::Right(view! { <Icon name=icon /> }),
    }
}

/// A count with a noun: "1 capture", "3 captures", "No captures".
pub fn count(number: usize, one: &str, many: &str) -> String {
    match number {
        0 => format!("No {many}"),
        1 => format!("1 {one}"),
        _ => format!("{number} {many}"),
    }
}

#[cfg(test)]
mod tests {
    use super::{count, kind_icon, pieces, raw_param};

    #[test]
    fn ranges_become_highlighted_pieces() {
        let parts = pieces("The Tithe Tide", &[(10, 14), (4, 6)]);
        let shown: Vec<(&str, bool)> = parts
            .iter()
            .map(|(text, hit)| (text.as_str(), *hit))
            .collect();
        assert_eq!(
            shown,
            [
                ("The ", false),
                ("Ti", true),
                ("the ", false),
                ("Tide", true)
            ],
            "sorted and split"
        );
        assert_eq!(pieces("abc", &[]), [("abc".to_owned(), false)], "no ranges");
        assert_eq!(
            pieces("", &[(0, 3)]),
            Vec::<(String, bool)>::new(),
            "empty text"
        );
    }

    #[test]
    fn bad_ranges_are_skipped() {
        let parts = pieces("Zoë rows", &[(2, 3), (0, 10), (1, 1)]);
        assert_eq!(
            parts,
            [("Zoë rows".to_owned(), false)],
            "split char, past end, empty"
        );
        let overlap = pieces("abcdef", &[(0, 3), (2, 4)]);
        assert_eq!(
            overlap,
            [("abc".to_owned(), true), ("def".to_owned(), false)],
            "overlap"
        );
    }

    #[test]
    fn query_values_are_found_in_both_forms() {
        assert_eq!(raw_param("?q=tide&tab=text", "tab"), Some("text"), "tidy");
        assert_eq!(raw_param("q=tide?theme=dark", "q"), Some("tide"), "sloppy");
        assert_eq!(raw_param("?sync?theme=dark", "sync"), Some(""), "bare flag");
        assert_eq!(raw_param("?q=tide", "tab"), None, "absent");
    }

    #[test]
    fn counts_read_naturally() {
        assert_eq!(count(0, "capture", "captures"), "No captures", "zero");
        assert_eq!(count(1, "capture", "captures"), "1 capture", "one");
        assert_eq!(count(4, "capture", "captures"), "4 captures", "many");
        assert_eq!(kind_icon("scene"), "segment", "scene icon");
        assert_eq!(kind_icon("recipe"), "sticky_note_2", "unknown kind");
    }
}
