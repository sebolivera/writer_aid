//! `**bold**`, `*italic*` and `_italic_` on one line: the markers are hidden, the text
//! between them styled. Unpaired markers stay as typed.

use core::ops::Range;

/// The styled ranges of `body[line]` (true for bold); their markers join `hidden`.
/// Nothing inside `taken` (links) is paired.
pub fn find(
    body: &str,
    line: Range<usize>,
    taken: &[Range<usize>],
    hidden: &mut Vec<Range<usize>>,
) -> Vec<(Range<usize>, bool)> {
    let Some(text) = body.get(line.clone()) else {
        return Vec::new();
    };
    let mut used: Vec<bool> = (line.clone())
        .map(|at| taken.iter().any(|range| range.contains(&at)))
        .collect();
    let mut styled = Vec::new();
    for (marker, bold) in [("**", true), ("*", false), ("_", false)] {
        let mut from = 0;
        while let Some(open) = free(text, marker, from, &used) {
            let inner = open + marker.len();
            let opens = text.get(inner..).and_then(|rest| rest.chars().next());
            let word_before = text
                .get(..open)
                .and_then(|before| before.chars().next_back());
            let glued = marker == "_" && word_before.is_some_and(char::is_alphanumeric);
            if opens.is_none_or(char::is_whitespace) || glued {
                from = open + 1;
                continue;
            }
            let Some(close) = closing(text, marker, inner, &used) else {
                break;
            };
            for at in (open..inner).chain(close..close + marker.len()) {
                if let Some(slot) = used.get_mut(at) {
                    *slot = true;
                }
            }
            let base = line.start;
            hidden.push(base + open..base + inner);
            hidden.push(base + close..base + close + marker.len());
            styled.push((base + inner..base + close, bold));
            from = close + marker.len();
        }
    }
    styled
}

/// The next `marker` at or after `from` whose bytes are all free.
fn free(text: &str, marker: &str, mut from: usize, used: &[bool]) -> Option<usize> {
    loop {
        let at = from + text.get(from..)?.find(marker)?;
        if used.get(at..at + marker.len())?.iter().all(|taken| !taken) {
            return Some(at);
        }
        from = at + 1;
    }
}

/// The marker closing one opened before `inner`: not after a space, and for `_` not
/// followed by a letter.
fn closing(text: &str, marker: &str, inner: usize, used: &[bool]) -> Option<usize> {
    let mut from = inner + text.get(inner..)?.chars().next()?.len_utf8();
    loop {
        let at = free(text, marker, from, used)?;
        let before = text.get(..at).and_then(|it| it.chars().next_back());
        let after = text
            .get(at + marker.len()..)
            .and_then(|it| it.chars().next());
        let glued = marker == "_" && after.is_some_and(char::is_alphanumeric);
        if before.is_some_and(|ch| !ch.is_whitespace()) && !glued {
            return Some(at);
        }
        from = at + 1;
    }
}
