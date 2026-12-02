use serde_json::{Value, json};

use super::{Dot, KEY, Lineage, MAX_DOTS, Relation};

fn plain(text: &str) -> Value {
    json!({"id": "x", "text": text})
}

/// A stamped record built on `parent` by a new chain.
fn built(text: &str, parent: Option<&Value>) -> Value {
    let lineage = parent.map(Lineage::of);
    let mut record = plain(text);
    Lineage::stamp(&mut record, lineage.as_ref(), Dot::fresh().unwrap()).unwrap();
    record
}

fn compare(ours: &Value, theirs: &Value) -> Relation {
    Lineage::compare(&Lineage::of(ours), &Lineage::of(theirs))
}

#[test]
fn a_successor_is_proven_and_a_fork_is_not() {
    let first = built("one", None);
    let second = built("two", Some(&first));
    let third = built("three", Some(&second));
    let fork = built("fork", Some(&first));
    assert_eq!(compare(&first, &third), Relation::TheirsBuildsOnOurs);
    assert_eq!(compare(&third, &first), Relation::OursBuildsOnTheirs);
    assert_eq!(compare(&fork, &third), Relation::Unproven);
}

#[test]
fn a_missing_or_outdated_stamp_proves_nothing_either_way() {
    let first = built("one", None);
    let second = built("two", Some(&first));
    let mut kept = first.clone();
    kept["text"] = json!("changed under the old stamp");
    let dropped = plain("without a stamp");
    for bad in [&kept, &dropped] {
        for stamped in [&first, &second] {
            assert_eq!(compare(stamped, bad), Relation::Unproven);
            assert_eq!(compare(bad, stamped), Relation::Unproven);
        }
        let heir = built("heir", Some(bad));
        assert_eq!(compare(bad, &heir), Relation::Unproven, "kept as well");
        assert_eq!(compare(&first, &heir), Relation::Unproven);
        assert_eq!(heir[KEY]["dots"].as_array().unwrap().len(), 1);
    }
    assert_eq!(compare(&kept, &dropped), Relation::Unproven);
}

#[test]
fn malformed_stamps_prove_nothing() {
    let first = built("one", None);
    let second = built("two", Some(&first));
    let twice = json!([["a", 1], ["a", 2]]);
    for dots in [
        json!([]),
        json!("x"),
        json!([["a", -1]]),
        twice,
        json!([["a", 0]]),
    ] {
        let mut bad = second.clone();
        bad[KEY]["dots"] = dots;
        assert_eq!(compare(&first, &bad), Relation::Unproven, "{bad}");
    }
    for stamp in [json!(null), json!(7), json!({"of": 1})] {
        let mut bad = second.clone();
        bad[KEY] = stamp;
        assert_eq!(compare(&first, &bad), Relation::Unproven, "{bad}");
    }
}

#[test]
fn equal_dots_with_other_content_and_equal_content_with_other_dots() {
    let own = Dot::fresh().unwrap();
    let (mut one, mut two) = (plain("one"), plain("two"));
    Lineage::stamp(&mut one, None, own.clone()).unwrap();
    Lineage::stamp(&mut two, None, own).unwrap();
    assert_eq!(compare(&one, &two), Relation::Unproven, "a copied session");
    let (here, there) = (built("same", None), built("same", None));
    assert_eq!(compare(&here, &there), Relation::SameContent);
}

#[test]
fn a_chain_counts_up_and_never_wraps() {
    let first = built("one", None);
    let lineage = Lineage::of(&first);
    let mut second = plain("two");
    Lineage::stamp(&mut second, Some(&lineage), lineage.next().unwrap()).unwrap();
    assert_eq!(compare(&first, &second), Relation::TheirsBuildsOnOurs);
    assert_eq!(second[KEY]["dots"].as_array().unwrap().len(), 1, "one dot");
    let mut last = second.clone();
    last[KEY]["dots"][0][1] = json!(u64::MAX);
    assert_eq!(Lineage::of(&last).next(), None, "a new chain is needed");
    assert_eq!(Lineage::of(&plain("x")).next(), None, "nothing to go on");
}

#[test]
fn a_long_history_is_cut_safely() {
    let first = built("first", None);
    let mut latest = first.clone();
    for number in 0..MAX_DOTS + 5 {
        let next = built(&number.to_string(), Some(&latest));
        assert_eq!(compare(&latest, &next), Relation::TheirsBuildsOnOurs);
        latest = next;
    }
    assert_eq!(compare(&first, &latest), Relation::Unproven, "forgotten");
    assert_eq!(latest[KEY]["dots"].as_array().unwrap().len(), MAX_DOTS);
}

#[test]
fn key_order_does_not_matter() {
    let one: Value = serde_json::from_str(r#"{"a":1,"b":{"c":2,"d":[3]}}"#).unwrap();
    let two: Value = serde_json::from_str(r#"{"b":{"d":[3],"c":2},"a":1}"#).unwrap();
    assert!(Lineage::of(&one) == Lineage::of(&two), "the same record");
}

#[test]
fn an_earlier_write_of_a_chain_never_covers_a_later_one() {
    let first = built("one", None);
    let lineage = Lineage::of(&first);
    let mut second = plain("two");
    Lineage::stamp(&mut second, Some(&lineage), lineage.next().unwrap()).unwrap();
    let fork = built("edited from a backup of one", Some(&first));
    assert_eq!(compare(&fork, &second), Relation::Unproven);
    assert_eq!(compare(&second, &fork), Relation::Unproven);
}

#[test]
fn two_versions_that_claim_each_other_prove_nothing() {
    let (mut one, mut two) = (built("one", None), built("two", None));
    let dot = |record: &Value| record[KEY]["dots"][0].clone();
    let dots = [dot(&one), dot(&two)];
    one[KEY]["dots"] = json!([&dots[1], &dots[0]]);
    two[KEY]["dots"] = json!(dots);
    assert_eq!(compare(&one, &two), Relation::Unproven);
    assert_eq!(compare(&two, &one), Relation::Unproven);
}

#[test]
fn unknown_keys_of_a_stamp_survive_every_rewrite_at_every_level() {
    let later = json!({"deep": [1, {"deeper": true}], "ratio": 0.5});
    let mut first = built("one", None);
    first[KEY]["later"] = later.clone();
    first[KEY]["signed"] = json!("by a newer version");
    let second = built("two", Some(&first));
    let third = built("three", Some(&second));
    for version in [&second, &third] {
        assert_eq!(version[KEY]["later"], later, "kept");
        assert_eq!(version[KEY]["signed"], "by a newer version", "kept");
    }
    assert_eq!(
        compare(&first, &third),
        Relation::TheirsBuildsOnOurs,
        "still sound"
    );
    let mut unseen = plain("over an unseen version");
    let replaced = Lineage::of(&first);
    Lineage::stamp_with(&mut unseen, None, Dot::fresh().unwrap(), replaced.extra()).unwrap();
    assert_eq!(unseen[KEY]["later"], later, "kept without a parent too");
    assert_eq!(
        compare(&first, &unseen),
        Relation::Unproven,
        "and claims nothing"
    );
}
