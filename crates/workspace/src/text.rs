//! Text helpers: folded names, capture titles and bodies with links turned into text.

use wa_domain::{Link, LinkTarget, Page, PageId, find_links};

/// Longest capture title, in characters.
const TITLE_MAX: usize = 60;

/// `name` trimmed and lowercased, for resolving title links and sorting.
pub(crate) fn fold(name: &str) -> String {
    name.trim().to_lowercase()
}

/// Sort key putting pages in title order.
pub(crate) fn title_key(page: &Page) -> (String, PageId) {
    (fold(&page.meta.title), page.id)
}

/// Title of a capture: its first non-blank line, cut to at most 60 characters.
pub(crate) fn capture_title(text: &str) -> Option<String> {
    let line = text.lines().map(str::trim).find(|line| !line.is_empty())?;
    if line.chars().count() <= TITLE_MAX {
        return Some(line.to_owned());
    }
    let cut: String = line.chars().take(TITLE_MAX - 1).collect();
    Some(format!("{}…", cut.trim_end()))
}

/// `text` with every link replaced by what `visible` says it shows.
pub(crate) fn replace_links(text: &str, visible: impl Fn(&Link) -> String) -> String {
    let mut out = String::with_capacity(text.len());
    let mut from = 0;
    for link in find_links(text) {
        out.push_str(text.get(from..link.start).unwrap_or_default());
        out.push_str(&visible(&link));
        from = link.end;
    }
    out.push_str(text.get(from..).unwrap_or_default());
    out
}

/// What a link shows without looking anything up: its label, else its title text.
pub(crate) fn shown(link: &Link) -> String {
    match (&link.label, &link.target) {
        (Some(label), _) => label.clone(),
        (None, LinkTarget::Title(title)) => title.clone(),
        (None, LinkTarget::Page(_)) => String::new(),
    }
}

/// `body` with links replaced by the text they show, as the search index sees it.
pub(crate) fn plain(body: &str) -> String {
    replace_links(body, shown)
}

/// The first `max` characters of `text`, cut after a whole word, with `…` when cut.
pub(crate) fn head(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let mut chars = text.chars();
    let kept: String = chars.by_ref().take(max).collect();
    let whole = if chars.next().is_some_and(char::is_whitespace) {
        kept.as_str()
    } else {
        kept.rsplit_once(char::is_whitespace)
            .map_or(kept.as_str(), |(start, _)| start)
    };
    format!("{}…", whole.trim_end())
}

/// The last `max` characters of `text`, cut before a whole word, with `…` when cut.
pub(crate) fn tail(text: &str, max: usize) -> String {
    let count = text.chars().count();
    if count <= max {
        return text.to_owned();
    }
    let mut chars = text.chars();
    let boundary = chars
        .by_ref()
        .nth(count - max - 1)
        .is_some_and(char::is_whitespace);
    let kept: String = chars.collect();
    let whole = if boundary {
        kept.as_str()
    } else {
        kept.split_once(char::is_whitespace)
            .map_or(kept.as_str(), |(_, end)| end)
    };
    format!("…{}", whole.trim_start())
}

#[cfg(test)]
mod tests {
    use super::{capture_title, head, plain, tail};

    #[test]
    fn capture_titles_use_the_first_line() {
        assert_eq!(
            capture_title("\n  idea  \nmore"),
            Some("idea".to_owned()),
            "first non-blank line"
        );
        assert_eq!(capture_title(" \n\t"), None, "blank text has no title");
        let long = "word ".repeat(20);
        let title = capture_title(&long).unwrap();
        assert_eq!(
            title.chars().count(),
            60,
            "cut to 60 characters with the ellipsis"
        );
        assert!(title.ends_with('…'), "marked as cut");
    }

    #[test]
    fn plain_text_keeps_what_links_show() {
        let body = "See [[Maren|the keeper]] and [[Iris]] or [[@0123456789abcdefghjkmnpqrs]].";
        assert_eq!(
            plain(body),
            "See the keeper and Iris or .",
            "labels and titles stay"
        );
    }

    #[test]
    fn excerpts_cut_on_words() {
        assert_eq!(head("short", 10), "short", "short text is kept");
        assert_eq!(
            head("one two three", 9),
            "one two…",
            "head drops a cut word"
        );
        assert_eq!(
            head("one two three", 7),
            "one two…",
            "head keeps a word ending at the cut"
        );
        assert_eq!(tail("one two three", 8), "…three", "tail drops a cut word");
        assert_eq!(
            tail("one two three", 9),
            "…two three",
            "tail keeps a word starting at the cut"
        );
        assert_eq!(tail("tiny", 10), "tiny", "short tail is kept");
    }
}
