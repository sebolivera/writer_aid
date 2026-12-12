//! Text anchors: a quoted passage with a little context, found again after edits.

use core::ops::Range;

use serde::{Deserialize, Serialize};

use crate::page::Extra;

/// Characters of context kept on each side of the quote.
const CONTEXT_CHARS: usize = 32;
/// Longest quote, in UTF-8 bytes.
const MAX_QUOTE: usize = 4000;
/// Most places a quote may be found at; past that the mark counts as detached.
const MAX_CANDIDATES: usize = 10_000;

/// Where a mark sits: the quoted text, a little text before and after, and the byte
/// offset it had when it was made.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Anchor {
    /// The passage, exactly as it was.
    pub quote: String,
    /// Up to 32 characters just before it.
    #[serde(default)]
    pub prefix: String,
    /// Up to 32 characters just after it.
    #[serde(default)]
    pub suffix: String,
    /// Its UTF-8 byte offset when it was made; only a hint.
    #[serde(default)]
    pub offset: u32,
    /// Keys this version does not know; written back untouched.
    #[serde(flatten)]
    pub extra: Extra,
}

impl Anchor {
    /// The anchor of `body[range]`; `None` if the range is empty, too long, or not on
    /// character boundaries.
    pub fn around(body: &str, range: Range<usize>) -> Option<Self> {
        let quote = body.get(range.clone())?;
        if quote.is_empty() || quote.len() > MAX_QUOTE {
            return None;
        }
        let before = body.get(..range.start)?;
        let after = body.get(range.end..)?;
        let skip = before.chars().count().saturating_sub(CONTEXT_CHARS);
        Some(Self {
            quote: quote.to_owned(),
            prefix: before.chars().skip(skip).collect(),
            suffix: after.chars().take(CONTEXT_CHARS).collect(),
            offset: u32::try_from(range.start).unwrap_or(u32::MAX),
            extra: Extra::new(),
        })
    }

    /// Where the passage is in `body` now; `None` once it is gone (the mark is detached).
    ///
    /// Of several places holding the quote, the one whose surroundings match the most
    /// context wins, then the one nearest the old offset. Rather than guess, it answers
    /// `None` when two places are equally good or the quote is found too often.
    pub fn locate(&self, body: &str) -> Option<Range<usize>> {
        if self.quote.is_empty() {
            return None;
        }
        let hint = usize::try_from(self.offset).unwrap_or(usize::MAX);
        let mut best: Option<(usize, usize, usize)> = None;
        let mut tied = false;
        for (seen, start) in occurrences(body, &self.quote).enumerate() {
            if seen >= MAX_CANDIDATES {
                return None;
            }
            let end = start + self.quote.len();
            let fit = shared_tail(body.get(..start)?, &self.prefix)
                + shared_head(body.get(end..)?, &self.suffix);
            let rank = (fit, core::cmp::Reverse(start.abs_diff(hint)));
            match best.map(|(_, held_fit, held_distance)| {
                rank.cmp(&(held_fit, core::cmp::Reverse(held_distance)))
            }) {
                None | Some(core::cmp::Ordering::Greater) => {
                    best = Some((start, fit, start.abs_diff(hint)));
                    tied = false;
                },
                Some(core::cmp::Ordering::Equal) => tied = true,
                Some(core::cmp::Ordering::Less) => {},
            }
        }
        if tied {
            return None;
        }
        best.map(|(start, _, _)| start..start + self.quote.len())
    }
}

/// Every byte offset where `needle` starts in `hay`, overlapping ones included.
fn occurrences<'a>(hay: &'a str, needle: &'a str) -> impl Iterator<Item = usize> + 'a {
    let mut from = 0;
    core::iter::from_fn(move || {
        let found = from + hay.get(from..)?.find(needle)?;
        let step = hay.get(found..)?.chars().next().map_or(1, char::len_utf8);
        from = found + step;
        Some(found)
    })
}

/// How many characters `text` ends with that `context` also ends with.
fn shared_tail(text: &str, context: &str) -> usize {
    text.chars()
        .rev()
        .zip(context.chars().rev())
        .take_while(|(a, b)| a == b)
        .count()
}

/// How many characters `text` starts with that `context` also starts with.
fn shared_head(text: &str, context: &str) -> usize {
    text.chars()
        .zip(context.chars())
        .take_while(|(a, b)| a == b)
        .count()
}
