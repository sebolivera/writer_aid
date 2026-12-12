use std::collections::BTreeSet;

use wa_api::{Finding, FindingKind, PageSummary, Why};
use wa_domain::{KindKey, PageId, Timestamp};

use super::{Filter, explain, open_href, shown};

fn summary(n: u8, title: &str) -> PageSummary {
    PageSummary {
        id: PageId::from_bytes([n; 16]),
        title: title.to_owned(),
        kind: KindKey::new("scene").unwrap(),
        status: None,
        synopsis: String::new(),
        words: 0,
        updated: Timestamp::from_millis(0),
    }
}

fn finding(kind: FindingKind, key: &str) -> Finding {
    Finding {
        kind,
        severity: kind.severity(),
        page: summary(1, "Grave"),
        at: None,
        other: Some(summary(2, "Thessaly")),
        why: None,
        name: String::new(),
        when: "Day 151".to_owned(),
        other_when: "Day 101".to_owned(),
        excerpt: None,
        key: key.to_owned(),
    }
}

#[test]
fn filters_keep_their_family_and_hide_hidden_keys() {
    let all = vec![
        finding(FindingKind::DanglingLink, "a"),
        finding(FindingKind::Undated, "b"),
        finding(FindingKind::OutOfOrder, "c"),
        finding(FindingKind::AfterDeath, "d"),
        finding(FindingKind::Relationship, "e"),
    ];
    let none = BTreeSet::new();
    let keys = |found: Vec<Finding>| found.into_iter().map(|it| it.key).collect::<Vec<_>>();
    assert_eq!(keys(shown(&all, Filter::All, &none)).len(), 5);
    assert_eq!(keys(shown(&all, Filter::Dates, &none)), ["b", "c"]);
    assert_eq!(keys(shown(&all, Filter::Lives, &none)), ["d"]);
    let hidden = BTreeSet::from(["c".to_owned()]);
    assert_eq!(keys(shown(&all, Filter::Dates, &hidden)), ["b"], "hidden");
}

#[test]
fn sentences_say_check_never_error() {
    let mut death = finding(FindingKind::AfterDeath, "d");
    death.at = Some(14);
    let words = explain(&death);
    assert!(
        words.contains("“Thessaly” on Day 151, after their death on Day 101"),
        "{words}"
    );
    assert!(!words.to_lowercase().contains("error"));
    assert!(open_href(&death).ends_with("?at=14"), "opens at the spot");
    let mut link = finding(FindingKind::DanglingLink, "a");
    link.why = Some(Why::NoPage);
    link.name = "The Drowned Bell".to_owned();
    assert_eq!(
        explain(&link),
        "Links to “The Drowned Bell”, but no page is called that."
    );
    let mut odd = finding(FindingKind::Relationship, "e");
    odd.why = Some(Why::Trashed);
    odd.name = "cousin of".to_owned();
    assert_eq!(
        explain(&odd),
        "“cousin of” “Thessaly” — a page in the trash."
    );
    assert!(open_href(&odd).ends_with("?details"), "the relationships");
}
