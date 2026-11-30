//! Word segmentation shared by indexing and querying.

use std::borrow::Cow;

use unicode_segmentation::UnicodeSegmentation;

use crate::norm::normalize_word;

/// Words of `text` as `(start_byte, end_byte, normalised_key)`, skipping empty keys.
pub(crate) fn words(text: &str) -> impl Iterator<Item = (usize, usize, Cow<'_, str>)> {
    text.unicode_word_indices().filter_map(|(start, word)| {
        let key = normalize_word(word);
        (!key.is_empty()).then(|| (start, start.saturating_add(word.len()), key))
    })
}
