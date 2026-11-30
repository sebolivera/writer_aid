//! Unit tests; property and perf tests live in submodules.

mod perf;
mod props;

use wa_domain::{KindKey, PageId};

use crate::{Index, SearchDoc};

fn pid(n: u8) -> PageId {
    let mut bytes = [0_u8; 16];
    bytes[15] = n;
    PageId::from_bytes(bytes)
}

fn kind(key: &str) -> KindKey {
    KindKey::new(key).unwrap()
}

fn doc(n: u8, title: &str, aliases: &[&str], k: &str, body: &str) -> SearchDoc {
    SearchDoc {
        id: pid(n),
        title: title.to_owned(),
        aliases: aliases.iter().map(|a| (*a).to_owned()).collect(),
        kind: kind(k),
        body: body.to_owned(),
    }
}

fn sample() -> Index {
    let mut index = Index::new();
    index.upsert(doc(
        1,
        "Élodie Martin",
        &["Lodie"],
        "character",
        "A baker from Lyon who loves bread.",
    ));
    index.upsert(doc(2, "Elodie", &[], "note", "Short note."));
    index.upsert(doc(
        3,
        "The Great Escape",
        &[],
        "scene",
        "They escaped through the tunnel at night.",
    ));
    index.upsert(doc(
        4,
        "Grand Escape Plan",
        &[],
        "note",
        "Plan: bread, tunnel, night. Tunnel again.",
    ));
    index
}

#[test]
fn exact_beats_prefix_beats_fuzzy() {
    let hits = sample().titles("elodie", 10);
    assert_eq!(hits.first().map(|h| h.id), Some(pid(2)));
    assert_eq!(hits.get(1).map(|h| h.id), Some(pid(1)));
}

#[test]
fn ranges_are_original_bytes() {
    let hits = sample().titles("elod", 10);
    let hit = hits.iter().find(|h| h.id == pid(1)).unwrap();
    assert_eq!(hit.ranges, vec![(0, 5)]);
    assert_eq!("Élodie Martin".get(0..5), Some("Élod"));
}

#[test]
fn alias_match_is_reported() {
    let hits = sample().titles("lodie", 10);
    let hit = hits.iter().find(|h| h.id == pid(1)).unwrap();
    assert_eq!(hit.alias.as_deref(), Some("Lodie"));
}

#[test]
fn subsequence_prefers_word_starts() {
    let hits = sample().titles("ge", 10);
    assert_eq!(hits.len(), 2);
    let fuzzy = sample().titles("gtescape", 10);
    assert_eq!(fuzzy.first().map(|h| h.id), Some(pid(3)));
}

#[test]
fn no_match_and_limit() {
    let index = sample();
    assert_eq!(index.titles("zzz", 10).len(), 0, "expected no results");
    assert_eq!(index.titles("", 10).len(), 0, "expected no results");
    assert_eq!(index.titles("e", 2).len(), 2);
}

#[test]
fn text_requires_all_words_last_as_prefix() {
    let index = sample();
    let hits = index.text("tunnel nig", &[], 10);
    assert_eq!(hits.len(), 2);
    assert_eq!(hits.first().map(|h| h.id), Some(pid(4)));
    assert_eq!(
        index.text("tunnel zebra", &[], 10).len(),
        0,
        "expected no results"
    );
    assert_eq!(
        index.text("tun escape", &[], 10).len(),
        0,
        "expected no results"
    );
}

#[test]
fn text_is_diacritic_insensitive_and_filters_kinds() {
    let index = sample();
    assert_eq!(index.text("ELODIE", &[], 10).len(), 2);
    let only = index.text("elodie", &[kind("note")], 10);
    assert_eq!(only.iter().map(|h| h.id).collect::<Vec<_>>(), vec![pid(2)]);
}

#[test]
fn title_boost_ranks_title_hits_first() {
    let mut index = Index::new();
    index.upsert(doc(1, "Other", &[], "note", "bread bread"));
    index.upsert(doc(2, "Bread", &[], "note", "bread"));
    assert_eq!(
        index.text("bread", &[], 10).first().map(|h| h.id),
        Some(pid(2))
    );
}

#[test]
fn snippet_cuts_with_ellipsis_and_ranges_fit() {
    let mut index = Index::new();
    let body = format!("{} needle {}", "alpha ".repeat(60), "omega ".repeat(60));
    index.upsert(doc(1, "T", &[], "note", &body));
    let hit = index.text("needle", &[], 1).remove(0);
    assert!(hit.snippet.starts_with('…') && hit.snippet.ends_with('…'));
    let (a, b) = hit.ranges[0];
    let (a, b) = (usize::try_from(a).unwrap(), usize::try_from(b).unwrap());
    assert_eq!(hit.snippet.get(a..b), Some("needle"));
    assert!(hit.snippet.chars().count() < 140);
}

#[test]
fn title_only_hit_has_leading_snippet() {
    let mut index = Index::new();
    index.upsert(doc(1, "Dragon", &[], "note", "Nothing here."));
    let hit = index.text("dragon", &[], 1).remove(0);
    assert_eq!(hit.snippet, "Nothing here.");
    assert_eq!(hit.ranges.len(), 0, "expected no results");
}

#[test]
fn upsert_replaces_and_remove_clears() {
    let mut index = sample();
    index.upsert(doc(3, "Renamed", &[], "scene", "completely different"));
    assert_eq!(index.len(), 4);
    assert_eq!(
        index.text("tunnel", &[kind("scene")], 10).len(),
        0,
        "expected no results"
    );
    for n in 1..=4 {
        index.remove(pid(n));
    }
    assert!(index.is_empty() && index.postings.is_empty());
}

#[test]
fn ordering_is_deterministic() {
    let mut index = Index::new();
    index.upsert(doc(2, "Same", &[], "note", "x"));
    index.upsert(doc(1, "Same", &[], "note", "x"));
    let ids: Vec<_> = index.titles("same", 10).iter().map(|h| h.id).collect();
    assert_eq!(ids, vec![pid(1), pid(2)]);
}
