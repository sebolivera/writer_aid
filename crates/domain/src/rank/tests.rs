use proptest::prelude::*;
use proptest::sample::Index;

use super::{Rank, RankError};

fn rank() -> impl Strategy<Value = Rank> {
    "[0-9A-Za-z]{0,6}[1-9A-Za-z]".prop_map(|text| Rank::parse(&text).unwrap())
}

fn text(low: Option<&str>, high: Option<&str>) -> String {
    let low = low.map(|text| Rank::parse(text).unwrap());
    let high = high.map(|text| Rank::parse(text).unwrap());
    Rank::between(low.as_ref(), high.as_ref())
        .as_str()
        .to_owned()
}

#[test]
fn initial_is_the_middle_digit() {
    assert_eq!(Rank::initial().as_str(), "V", "middle of the alphabet");
    assert_eq!(
        Rank::between(None, None),
        Rank::initial(),
        "no siblings means initial"
    );
}

#[test]
fn parse_checks_alphabet_and_last_digit() {
    for good in ["V", "0V", "z", "1", "Zz09a"] {
        assert_eq!(
            Rank::parse(good).unwrap().as_str(),
            good,
            "{good:?} is valid"
        );
    }
    for bad in ["", "V0", "0", "a-b", "é", "V "] {
        assert_eq!(Rank::parse(bad), Err(RankError), "{bad:?} is invalid");
    }
    let error = serde_json::from_str::<Rank>("\"V0\"").unwrap_err();
    assert!(
        error.to_string().contains("rank"),
        "serde validates too: {error}"
    );
}

#[test]
fn known_cases() {
    assert_eq!(text(Some("V"), None), "W", "append bumps a digit");
    assert_eq!(
        text(Some("z"), None),
        "zV",
        "append after the top digit goes deeper"
    );
    assert_eq!(text(None, Some("V")), "U", "prepend lowers a digit");
    assert_eq!(
        text(None, Some("1")),
        "0V",
        "prepend below the lowest digit goes deeper"
    );
    assert_eq!(text(Some("1"), Some("z")), "V", "wide gap takes the middle");
    assert_eq!(
        text(Some("V"), Some("W")),
        "VV",
        "adjacent digits go deeper"
    );
    assert_eq!(text(Some("V"), Some("VG")), "V8", "shared prefix is kept");
    assert_eq!(
        text(Some("W"), Some("W")),
        "X",
        "equal bounds sort after low"
    );
    assert_eq!(
        text(Some("X"), Some("W")),
        "Y",
        "reversed bounds sort after low"
    );
}

#[test]
fn repeated_appends_and_prepends_stay_short() {
    let mut last = Rank::initial();
    let mut first = Rank::initial();
    for _ in 0..1000 {
        let next = Rank::between(Some(&last), None);
        let previous = Rank::between(None, Some(&first));
        assert!(
            next > last && previous < first,
            "{previous:?} < {first:?}, {last:?} < {next:?}"
        );
        last = next;
        first = previous;
    }
    assert!(last.as_str().len() <= 40, "appends stay short: {last:?}");
    assert!(first.as_str().len() <= 40, "prepends stay short: {first:?}");
}

#[test]
fn repeated_middle_inserts_stay_short() {
    let low = Rank::initial();
    let mut high = Rank::between(Some(&low), None);
    for _ in 0..300 {
        let middle = Rank::between(Some(&low), Some(&high));
        assert!(
            low < middle && middle < high,
            "{low:?} < {middle:?} < {high:?}"
        );
        high = middle;
    }
    assert!(
        high.as_str().len() <= 300 / 5 + 3,
        "one digit per five halvings: {high:?}"
    );
}

proptest! {
    #[test]
    fn between_is_strictly_between(first in rank(), second in rank()) {
        let (low, high) = if first < second { (first, second) } else { (second, first) };
        let middle = Rank::between(Some(&low), Some(&high));
        prop_assert!(middle > low, "{middle:?} sorts after {low:?}");
        prop_assert!(low == high || middle < high, "{middle:?} sorts before {high:?}");
        prop_assert_eq!(Rank::parse(middle.as_str()), Ok(middle));
    }

    #[test]
    fn open_ends_extend_the_range(rank in rank()) {
        prop_assert!(Rank::between(Some(&rank), None) > rank, "append after {rank:?}");
        prop_assert!(Rank::between(None, Some(&rank)) < rank, "prepend before {rank:?}");
    }

    #[test]
    fn random_inserts_keep_order(positions in prop::collection::vec(any::<Index>(), 1..200)) {
        let mut ranks: Vec<Rank> = Vec::new();
        for position in &positions {
            let at = position.index(ranks.len() + 1);
            let rank = Rank::between(at.checked_sub(1).and_then(|i| ranks.get(i)), ranks.get(at));
            ranks.insert(at, rank);
        }
        prop_assert!(ranks.is_sorted_by(|low, high| low < high), "order kept: {ranks:?}");
        let longest = ranks.iter().map(|rank| rank.as_str().len()).max().unwrap_or(0);
        prop_assert!(longest <= positions.len() / 5 + 3, "short ranks: {longest}");
    }
}
