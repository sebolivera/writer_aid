//! Loose ends: `TK` placeholders and `%%comments%%` the writer leaves in the text.
//!
//! `TK` is the publishing convention for "to come": a gap to fill later.
//! Comments are notes to self; compile and export drop them.

/// What kind of loose end was found.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LooseEndKind {
    /// The word `TK` (uppercase, whole word).
    Tk,
    /// A `%%…%%` comment, possibly spanning lines.
    Comment,
}

/// One loose end in a body.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LooseEnd {
    /// TK or comment.
    pub kind: LooseEndKind,
    /// For TK: the trimmed line around it. For comments: the comment text.
    pub text: String,
    /// Byte offset where it starts.
    pub start: usize,
    /// Byte offset just after it ends.
    pub end: usize,
}

/// Byte ranges of one comment: markers included (`start..end`) and text only.
struct Span {
    start: usize,
    text_start: usize,
    text_end: usize,
    end: usize,
}

/// Every loose end in `body`, in order. An unclosed `%%` runs to the end of the body.
///
/// A `TK` inside a comment belongs to that comment and is not listed again.
pub fn loose_ends(body: &str) -> Vec<LooseEnd> {
    let spans = comment_spans(body);
    let mut found: Vec<LooseEnd> = spans
        .iter()
        .map(|span| LooseEnd {
            kind: LooseEndKind::Comment,
            text: body
                .get(span.text_start..span.text_end)
                .unwrap_or_default()
                .trim()
                .to_owned(),
            start: span.start,
            end: span.end,
        })
        .collect();
    let tks = body
        .match_indices("TK")
        .map(|(at, _)| at)
        .filter(|at| is_whole_word(body, *at) && !in_comment(&spans, *at))
        .map(|at| LooseEnd {
            kind: LooseEndKind::Tk,
            text: line_around(body, at).to_owned(),
            start: at,
            end: at + 2,
        });
    found.extend(tks);
    found.sort_by_key(|loose_end| loose_end.start);
    found
}

/// `body` without its `%%comments%%`; every other byte is kept as it was.
pub fn strip_comments(body: &str) -> String {
    let mut kept = String::with_capacity(body.len());
    let mut from = 0;
    for span in comment_spans(body) {
        kept.push_str(body.get(from..span.start).unwrap_or_default());
        from = span.end;
    }
    kept.push_str(body.get(from..).unwrap_or_default());
    kept
}

fn comment_spans(body: &str) -> Vec<Span> {
    let mut spans = Vec::new();
    let mut from = 0;
    while let Some(found) = body.get(from..).and_then(|rest| rest.find("%%")) {
        let start = from + found;
        let text_start = start + 2;
        let (text_end, end) = body
            .get(text_start..)
            .and_then(|rest| rest.find("%%"))
            .map_or((body.len(), body.len()), |close| {
                (text_start + close, text_start + close + 2)
            });
        spans.push(Span {
            start,
            text_start,
            text_end,
            end,
        });
        from = end;
    }
    spans
}

fn in_comment(spans: &[Span], at: usize) -> bool {
    let after = spans.partition_point(|span| span.start <= at);
    after
        .checked_sub(1)
        .and_then(|index| spans.get(index))
        .is_some_and(|span| at < span.end)
}

fn is_whole_word(body: &str, at: usize) -> bool {
    let before = body.get(..at).and_then(|text| text.chars().next_back());
    let after = body.get(at + 2..).and_then(|text| text.chars().next());
    !(before.is_some_and(is_word_char) || after.is_some_and(is_word_char))
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn line_around(body: &str, at: usize) -> &str {
    let start = body
        .get(..at)
        .and_then(|text| text.rfind('\n'))
        .map_or(0, |newline| newline + 1);
    let end = body
        .get(at..)
        .and_then(|text| text.find('\n'))
        .map_or(body.len(), |newline| at + newline);
    body.get(start..end).unwrap_or_default().trim()
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::{LooseEnd, LooseEndKind, loose_ends, strip_comments};

    fn summary(body: &str) -> Vec<(LooseEndKind, String, usize, usize)> {
        loose_ends(body)
            .into_iter()
            .map(
                |LooseEnd {
                     kind,
                     text,
                     start,
                     end,
                 }| (kind, text, start, end),
            )
            .collect()
    }

    #[test]
    fn finds_whole_word_tks_outside_comments() {
        let body = "Intro\n  She took the TK road. %% fix TK %%\nTKO, aTK, TK_1, éTK, tk\nTK’s end";
        let found = summary(body);
        let line = "She took the TK road. %% fix TK %%".to_owned();
        assert_eq!(found.len(), 3, "two TKs and one comment: {found:?}");
        assert_eq!(
            found[0],
            (LooseEndKind::Tk, line, 21, 23),
            "TK with its trimmed line"
        );
        assert_eq!(
            found[1],
            (LooseEndKind::Comment, "fix TK".to_owned(), 30, 42),
            "comment text"
        );
        assert_eq!(found[2].0, LooseEndKind::Tk, "apostrophe ends the word");
    }

    #[test]
    fn comments_span_lines_and_may_stay_open() {
        let body = "a %%one\ntwo%% b %% open";
        let found = summary(body);
        assert_eq!(
            found[0],
            (LooseEndKind::Comment, "one\ntwo".to_owned(), 2, 13),
            "multi-line"
        );
        assert_eq!(
            found[1],
            (LooseEndKind::Comment, "open".to_owned(), 16, 23),
            "runs to the end"
        );
        assert_eq!(strip_comments(body), "a  b ", "only comments are removed");
    }

    proptest! {
        #[test]
        fn strip_keeps_everything_else(before in "[^%]*", inside in "[^%]*", after in "[^%]*") {
            let closed = format!("{before}%%{inside}%%{after}");
            prop_assert_eq!(strip_comments(&closed), format!("{before}{after}"));
            prop_assert_eq!(strip_comments(&format!("{before}%%{inside}")), before.as_str());
            prop_assert_eq!(strip_comments(&before), before.as_str());
            let comment = loose_ends(&closed).into_iter().find(|end| end.kind == LooseEndKind::Comment);
            prop_assert_eq!(comment.map(|end| end.text), Some(inside.trim().to_owned()));
        }

        #[test]
        fn never_panics(body in any::<String>()) {
            for loose_end in loose_ends(&body) {
                prop_assert!(body.get(loose_end.start..loose_end.end).is_some(), "valid range");
            }
        }
    }
}
