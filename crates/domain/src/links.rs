//! Wiki links inside page bodies.
//!
//! Stored forms, all inside one line:
//! - `[[@<id>]]` and `[[@<id>|label]]`: link by page id (rename-safe; what the editor writes);
//! - `[[Title]]` and `[[Title|label]]`: link by title or alias, resolved when read.
//!
//! Between the brackets there is no `[`, `]` or line break, the target is not
//! blank and an `@` target is a valid id; anything else is plain text.

use crate::ids::PageId;

/// Characters that end the inside of a link.
const STOPS: [char; 4] = ['[', ']', '\n', '\r'];

/// Where a wiki link points.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkTarget {
    /// A page, by id.
    Page(PageId),
    /// A page, by title or alias, still to be resolved.
    Title(String),
}

/// A `[[…]]` link found in a body.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    /// What the link points at.
    pub target: LinkTarget,
    /// Custom text after `|`, if any.
    pub label: Option<String>,
    /// Byte offset of the opening `[[`.
    pub start: usize,
    /// Byte offset just after the closing `]]`.
    pub end: usize,
}

/// Every well-formed link in `body`, in order. Malformed brackets are ignored.
///
/// Targets and labels are trimmed; a blank label counts as no label.
pub fn find_links(body: &str) -> Vec<Link> {
    let mut links = Vec::new();
    let mut from = 0;
    while let Some(found) = body.get(from..).and_then(|rest| rest.find("[[")) {
        let start = from + found;
        if let Some(link) = link_at(body, start) {
            from = link.end;
            links.push(link);
        } else {
            from = start + 1;
        }
    }
    links
}

/// The markup for a link to `id`, such as `[[@<id>|label]]`.
///
/// `[`, `]`, `|` and line breaks are removed from the label, which is then
/// trimmed; a blank label is left out.
pub fn link_markup(id: PageId, label: Option<&str>) -> String {
    let kept: String = label
        .unwrap_or_default()
        .chars()
        .filter(|c| !matches!(c, '[' | ']' | '|') && !c.is_control())
        .collect();
    match kept.trim() {
        "" => format!("[[@{id}]]"),
        text => format!("[[@{id}|{text}]]"),
    }
}

/// The link whose `[[` sits at byte `start`, if it is well formed.
fn link_at(body: &str, start: usize) -> Option<Link> {
    let rest = body.get(start + 2..)?;
    let inner_len = rest.find(STOPS)?;
    if !rest.get(inner_len..)?.starts_with("]]") {
        return None;
    }
    let (target, label) = parse_inner(rest.get(..inner_len)?)?;
    Some(Link {
        target,
        label,
        start,
        end: start + inner_len + 4,
    })
}

fn parse_inner(inner: &str) -> Option<(LinkTarget, Option<String>)> {
    let (target, label) = match inner.split_once('|') {
        Some((target, label)) => (target.trim(), Some(label.trim())),
        None => (inner.trim(), None),
    };
    let target = match target.strip_prefix('@') {
        Some(id) => LinkTarget::Page(PageId::parse(id).ok()?),
        None if target.is_empty() => return None,
        None => LinkTarget::Title(target.to_owned()),
    };
    Some((
        target,
        label.filter(|label| !label.is_empty()).map(str::to_owned),
    ))
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::{Link, LinkTarget, find_links, link_markup};
    use crate::ids::PageId;

    const ID: &str = "0123456789abcdefghjkmnpqrs";

    fn id() -> PageId {
        PageId::parse(ID).unwrap()
    }

    fn title(text: &str) -> LinkTarget {
        LinkTarget::Title(text.to_owned())
    }

    #[test]
    fn finds_every_form() {
        let body = format!("A [[@{ID}]], [[@{ID}| her ]], [[Mira Vos]] and [[Mira|the pilot]].");
        let found: Vec<_> = find_links(&body)
            .into_iter()
            .map(|link| (link.target, link.label))
            .collect();
        let expected = vec![
            (LinkTarget::Page(id()), None),
            (LinkTarget::Page(id()), Some("her".to_owned())),
            (title("Mira Vos"), None),
            (title("Mira"), Some("the pilot".to_owned())),
        ];
        assert_eq!(found, expected, "all four forms are read");
    }

    #[test]
    fn offsets_are_bytes() {
        let found = find_links("é [[Café]] ü");
        let link = Link {
            target: title("Café"),
            label: None,
            start: 3,
            end: 12,
        };
        assert_eq!(found, vec![link], "offsets count UTF-8 bytes");
    }

    #[test]
    fn ignores_malformed_links() {
        for body in [
            "[[]]",
            "[[ | x]]",
            "[[a\nb]]",
            "[[a]b]]",
            "[[a",
            "a]]",
            "[[@short]]",
            "[a]",
        ] {
            assert_eq!(find_links(body), Vec::new(), "{body:?} holds no link");
        }
        let nested = find_links("[[[Bob]]]");
        assert_eq!(
            nested.first().map(|link| link.start),
            Some(1),
            "innermost brackets win"
        );
    }

    #[test]
    fn markup_cleans_labels() {
        assert_eq!(link_markup(id(), None), format!("[[@{ID}]]"), "no label");
        assert_eq!(
            link_markup(id(), Some(" |\n")),
            format!("[[@{ID}]]"),
            "blank label dropped"
        );
        assert_eq!(
            link_markup(id(), Some("a]|[b\nc")),
            format!("[[@{ID}|abc]]"),
            "breakers removed"
        );
    }

    proptest! {
        #[test]
        fn markup_round_trips(bytes in any::<[u8; 16]>(), label in any::<Option<String>>(),
                              prefix in any::<String>(), suffix in any::<String>()) {
            let page = PageId::from_bytes(bytes);
            let markup = link_markup(page, label.as_deref());
            let body = format!("{prefix}{markup}{suffix}");
            let kept: String = label
                .unwrap_or_default()
                .chars()
                .filter(|c| !matches!(c, '[' | ']' | '|') && !c.is_control())
                .collect();
            let expected = Link {
                target: LinkTarget::Page(page),
                label: Some(kept.trim().to_owned()).filter(|kept| !kept.is_empty()),
                start: prefix.len(),
                end: prefix.len() + markup.len(),
            };
            prop_assert!(find_links(&body).contains(&expected), "{expected:?} in {body:?}");
        }

        #[test]
        fn never_panics_and_offsets_are_valid(body in any::<String>()) {
            let mut previous_end = 0;
            for link in find_links(&body) {
                let text = body.get(link.start..link.end).unwrap_or_default();
                prop_assert!(text.starts_with("[[") && text.ends_with("]]"), "{text:?}");
                prop_assert!(link.start >= previous_end, "links do not overlap");
                previous_end = link.end;
            }
        }
    }
}
