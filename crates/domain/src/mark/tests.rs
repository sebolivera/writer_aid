use proptest::prelude::*;
use proptest::sample::Index;

use super::{Anchor, MarkRecord};

/// Text around the quote: never holds a character of the quote.
fn prose() -> impl Strategy<Value = String> {
    "[ab .\n]{0,60}"
}

/// A quote whose characters appear nowhere else.
fn quote() -> impl Strategy<Value = String> {
    "[XYZé]{1,12}"
}

/// One edit: where, how many bytes go, what comes in.
fn edits() -> impl Strategy<Value = Vec<(Index, usize, String)>> {
    prop::collection::vec((any::<Index>(), 0_usize..6, "[ab .\n]{0,8}"), 0..20)
}

/// Applies the edits that miss `quote`, moving it along; answers the text and its range.
fn edit_around(
    mut body: String,
    mut quote: core::ops::Range<usize>,
    edits: &[(Index, usize, String)],
) -> (String, core::ops::Range<usize>) {
    for (at, cut, put) in edits {
        let start = at.index(body.len() + 1);
        let end = (start + cut).min(body.len());
        let misses = end <= quote.start || start >= quote.end;
        if !misses || !body.is_char_boundary(start) || !body.is_char_boundary(end) {
            continue;
        }
        body.replace_range(start..end, put);
        if end <= quote.start {
            let moved = quote.start + put.len() - (end - start);
            quote = moved..moved + (quote.end - quote.start);
        }
    }
    (body, quote)
}

proptest! {
    #[test]
    fn edits_elsewhere_keep_the_anchor(
        before in prose(), passage in quote(), after in prose(), edits in edits(),
    ) {
        let body = format!("{before}{passage}{after}");
        let range = before.len()..before.len() + passage.len();
        let anchor = Anchor::around(&body, range.clone()).unwrap();
        let (edited, moved) = edit_around(body, range, &edits);
        prop_assert_eq!(edited.get(moved.clone()), Some(passage.as_str()));
        prop_assert_eq!(anchor.locate(&edited), Some(moved));
    }

    #[test]
    fn removed_text_detaches_the_anchor(
        before in prose(), passage in quote(), after in prose(), cut in any::<Index>(),
    ) {
        let body = format!("{before}{passage}{after}");
        let range = before.len()..before.len() + passage.len();
        let anchor = Anchor::around(&body, range).unwrap();
        let chars: Vec<char> = passage.chars().collect();
        let gone = cut.index(chars.len());
        let shorter: String = chars.iter().enumerate()
            .filter(|(at, _)| *at != gone).map(|(_, ch)| ch).collect();
        let edited = format!("{before}{shorter}{after}");
        prop_assert_eq!(anchor.locate(&edited), None);
    }
}

#[test]
fn context_picks_among_repeated_quotes() {
    let body = "He said no. Then she said no. Later they said no.";
    let second = body.find("she said no").unwrap() + "she said ".len();
    let anchor = Anchor::around(body, second..second + 2).unwrap();
    let edited = format!("A new opening line. {body}");
    let found = anchor.locate(&edited).unwrap();
    assert_eq!(
        found.start,
        second + "A new opening line. ".len(),
        "the same one"
    );
    let mut lost = anchor;
    lost.prefix.clear();
    lost.suffix.clear();
    lost.offset = 0;
    assert_eq!(
        lost.locate(body).map(|it| it.start),
        Some(8),
        "nearest the offset"
    );
}

#[test]
fn overlapping_quotes_are_all_candidates() {
    let body = "aaa";
    let anchor = Anchor::around(body, 1..3).unwrap();
    assert_eq!(
        anchor.locate(body),
        Some(1..3),
        "the second of two overlapping"
    );
}

#[test]
fn anchors_refuse_ranges_they_cannot_hold() {
    let body = "Zoë écrit.";
    assert!(Anchor::around(body, 2..2).is_none(), "empty");
    assert!(Anchor::around(body, 3..5).is_none(), "inside a character");
    assert!(Anchor::around(body, 0..99).is_none(), "past the end");
    let long = "x".repeat(4001);
    assert!(Anchor::around(&long, 0..4001).is_none(), "too long");
    let anchor = Anchor::around(body, 5..11).unwrap();
    assert_eq!(
        (anchor.prefix.as_str(), anchor.quote.as_str()),
        ("Zoë ", "écrit")
    );
    assert_eq!(anchor.suffix, ".", "context stops at the ends");
}

#[test]
fn context_is_at_most_32_characters() {
    let body = format!("{}QUOTE{}", "é".repeat(50), "ü".repeat(50));
    let start = body.find('Q').unwrap();
    let anchor = Anchor::around(&body, start..start + 5).unwrap();
    assert_eq!(anchor.prefix.chars().count(), 32, "before");
    assert_eq!(anchor.suffix.chars().count(), 32, "after");
    assert_eq!(anchor.locate(&body), Some(start..start + 5), "found");
}

#[test]
fn records_are_tagged_and_keep_their_id() {
    let id = "00000000000000000000000001";
    let gone = format!(r#"{{"state":"gone","id":"{id}","page":"{id}","deleted":5}}"#);
    let record: MarkRecord = serde_json::from_str(&gone).unwrap();
    assert_eq!(record.id().to_string(), id, "the id");
    assert_eq!(
        serde_json::to_string(&record).unwrap(),
        gone,
        "written back"
    );
}

#[test]
fn it_never_guesses_between_equal_places_or_past_the_cap() {
    let anchor = Anchor::around("ab", 0..1).unwrap();
    let mut lost = anchor;
    lost.prefix.clear();
    lost.suffix.clear();
    lost.offset = 2;
    assert_eq!(lost.locate("a_ _a"), None, "two places, equally near");
    let body = format!("{}a", "b ".repeat(10_001).replace('b', "a"));
    let mut far = Anchor::around(&body, body.len() - 1..body.len()).unwrap();
    far.offset = u32::try_from(body.len() - 1).unwrap();
    assert_eq!(far.locate(&body), None, "too many places to be sure");
}
