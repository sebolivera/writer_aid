//! Word counting that matches what a writer would count by hand.

use unicode_segmentation::UnicodeSegmentation;

use crate::links::{LinkTarget, find_links};
use crate::markers::strip_comments;

/// Number of words in `body`.
///
/// Comments are skipped, links count their visible text (label, or nothing for
/// id links without a label), and Markdown symbols (`#`, `*`, `>`, `-`) are not words.
pub fn count_words(body: &str) -> u32 {
    let text = strip_comments(body);
    let mut total = 0_u32;
    let mut from = 0;
    for link in find_links(&text) {
        let visible = match (&link.target, &link.label) {
            (_, Some(label)) => label.as_str(),
            (LinkTarget::Title(title), None) => title.as_str(),
            (LinkTarget::Page(_), None) => "",
        };
        let before = text.get(from..link.start).unwrap_or_default();
        total = total
            .saturating_add(plain_words(before))
            .saturating_add(plain_words(visible));
        from = link.end;
    }
    total.saturating_add(plain_words(text.get(from..).unwrap_or_default()))
}

/// Words in text without links or comments: word-bound segments holding a letter or digit.
fn plain_words(text: &str) -> u32 {
    let count = text
        .split_word_bounds()
        .filter(|segment| segment.chars().any(char::is_alphanumeric))
        .count();
    u32::try_from(count).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::count_words;

    const ID: &str = "0123456789abcdefghjkmnpqrs";

    #[test]
    fn counts_prose_like_a_person() {
        assert_eq!(count_words(""), 0, "empty");
        assert_eq!(
            count_words("She didn't run — she flew."),
            5,
            "apostrophes stay inside words"
        );
        assert_eq!(
            count_words("Café au lait, 3.5 cups"),
            5,
            "accents and numbers"
        );
    }

    #[test]
    fn markdown_symbols_are_not_words() {
        let body = "# Title\n\n> **Bold** move\n\n- one\n* two\n\n---\n";
        assert_eq!(count_words(body), 5, "only the words count");
    }

    #[test]
    fn comments_are_skipped() {
        assert_eq!(
            count_words("one %%two three%% four %% five"),
            2,
            "closed and open comments"
        );
    }

    #[test]
    fn links_count_their_visible_text() {
        let body =
            format!("[[@{ID}]] met [[@{ID}|the old captain]] at [[Port Haven]] near [[Quay|it]]");
        assert_eq!(
            count_words(&body),
            3 + 3 + 2 + 1,
            "id link without label adds nothing"
        );
    }
}
