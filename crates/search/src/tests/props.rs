//! Property tests: no panics, valid ranges, clean removal.

use proptest::prelude::*;

use super::{doc, pid};
use crate::Index;

fn on_boundaries(text: &str, ranges: &[(u32, u32)]) -> bool {
    ranges.iter().all(|&(a, b)| {
        let (a, b) = (usize::try_from(a).unwrap(), usize::try_from(b).unwrap());
        a <= b && text.is_char_boundary(a) && text.is_char_boundary(b) && b <= text.len()
    })
}

proptest! {
    #[test]
    fn never_panics_and_ranges_valid(title in "\\PC{0,30}", body in "\\PC{0,400}", q in "\\PC{0,8}") {
        let mut index = Index::new();
        index.upsert(doc(1, &title, &[&title], "note", &body));
        for hit in index.titles(&q, 5) {
            let shown = hit.alias.as_deref().unwrap_or(&title);
            prop_assert!(on_boundaries(shown, &hit.ranges));
        }
        for hit in index.text(&q, &[], 5) {
            prop_assert!(on_boundaries(&hit.snippet, &hit.ranges));
        }
    }

    #[test]
    fn upsert_then_remove_is_empty(titles in prop::collection::vec("\\PC{0,12}", 0..6), body in "\\PC{0,100}") {
        let mut index = Index::new();
        for (n, t) in titles.iter().enumerate() {
            index.upsert(doc(u8::try_from(n).unwrap(), t, &[], "note", &body));
        }
        for n in 0..titles.len() {
            index.remove(pid(u8::try_from(n).unwrap()));
        }
        prop_assert!(index.is_empty());
        prop_assert!(index.postings.is_empty());
    }
}
