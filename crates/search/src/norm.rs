//! Case- and diacritic-insensitive normalisation that remembers original byte spans.

use std::borrow::Cow;

use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

/// Byte range `(start, end)` in some original text.
pub(crate) type Span = (u32, u32);

/// Saturating conversion for byte offsets.
pub(crate) fn to_u32(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// Normalised characters, each tied to the span of the original character it came from.
#[derive(Clone, Debug, Default)]
pub(crate) struct Norm {
    pub(crate) chars: Vec<char>,
    pub(crate) spans: Vec<Span>,
}

impl Norm {
    /// NFD, drop combining marks, lowercase.
    pub(crate) fn new(text: &str) -> Self {
        let mut out = Self::default();
        for (start, ch) in text.char_indices() {
            let span = (to_u32(start), to_u32(start.saturating_add(ch.len_utf8())));
            if ch.is_ascii() {
                out.push(ch.to_ascii_lowercase(), span);
                continue;
            }
            for part in core::iter::once(ch)
                .nfd()
                .filter(|c| !is_combining_mark(*c))
            {
                for low in part.to_lowercase() {
                    out.push(low, span);
                }
            }
        }
        out
    }

    fn push(&mut self, ch: char, span: Span) {
        self.chars.push(ch);
        self.spans.push(span);
    }

    /// Original byte ranges covering the given normalised positions, merged when touching.
    pub(crate) fn ranges(&self, positions: &[usize]) -> Vec<Span> {
        let mut out: Vec<Span> = Vec::new();
        for span in positions.iter().filter_map(|p| self.spans.get(*p)) {
            match out.last_mut() {
                Some(last) if last.1 >= span.0 => last.1 = last.1.max(span.1),
                _ => out.push(*span),
            }
        }
        out
    }
}

/// Normalised form of a single word, as stored in the inverted index.
pub(crate) fn normalize_word(word: &str) -> Cow<'_, str> {
    if !word.is_ascii() {
        Cow::Owned(Norm::new(word).chars.into_iter().collect())
    } else if word.bytes().any(|b| b.is_ascii_uppercase()) {
        Cow::Owned(word.to_ascii_lowercase())
    } else {
        Cow::Borrowed(word)
    }
}
