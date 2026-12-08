use std::fmt::Write as _;
use std::time::{Duration, Instant};

use super::harvest_names;

fn names(bodies: &[&str], known: &[&str], min: u32) -> Vec<(String, u32)> {
    let known: Vec<String> = known.iter().map(|name| (*name).to_owned()).collect();
    harvest_names(bodies, &known, min)
        .into_iter()
        .map(|found| (found.name, found.count))
        .collect()
}

fn pairs(list: &[(&str, u32)]) -> Vec<(String, u32)> {
    list.iter()
        .map(|(name, count)| ((*name).to_owned(), *count))
        .collect()
}

#[test]
fn ranks_names_by_count() {
    let bodies = [
        "She met Odalys Pell at the gate. Then Wick came. Odalys Pell laughed.",
        "Wick said nothing. Later, Odalys Pell left with Wick and Bram.",
    ];
    assert_eq!(
        names(&bodies, &[], 2),
        pairs(&[("Odalys Pell", 3), ("Wick", 3)]),
        "most frequent first; Bram is seen once"
    );
}

#[test]
fn sentence_starts_alone_do_not_make_a_name() {
    let bodies = [
        "Morning came. Morning went.\nMorning again",
        "\"Morning,\" she said.",
    ];
    assert_eq!(
        names(&bodies, &[], 2),
        Vec::new(),
        "only ever sentence-initial"
    );
    let inner = ["Morning came. Then Morning went.", "Morning."];
    assert_eq!(
        names(&inner, &[], 2),
        pairs(&[("Morning", 3)]),
        "once inside a sentence is enough"
    );
}

#[test]
fn stop_words_known_names_and_markup_are_left_out() {
    let body = "The Archive stood. She saw The Archive and the Lamp. The Lamp. I saw her, Iris. \
                Then Iris left Iris Vantongeren and TK TK TK. [[Wick]] [[Wick]] [[Wick]]\n\
                # Heading Heading\n# Heading Heading";
    assert_eq!(
        names(&[body], &["iris vantongeren", "Lamp"], 2),
        pairs(&[("Archive", 2)]),
        "stop words trimmed, known names and their words, all caps, links and headings skipped"
    );
}

#[test]
fn possessives_and_elisions_leave_the_bare_name() {
    let bodies = ["Iris's cup and Iris’ book. Elle va à l’Archive, puis d'Archive en Archive."];
    assert_eq!(
        names(&bodies, &[], 2),
        pairs(&[("Archive", 3), ("Iris", 2)]),
        "the bare names are counted"
    );
}

#[test]
fn sentence_openers_fall_off_known_runs() {
    let bodies = [
        "Later Odalys Pell sang. She met Odalys Pell.",
        "Suddenly Odalys Pell left.",
    ];
    let known: Vec<String> = Vec::new();
    let found = harvest_names(&bodies, &known, 1);
    let pell = found.first().map(|name| {
        (
            name.name.as_str(),
            name.count,
            name.examples.first().map(|e| e.start),
        )
    });
    assert_eq!(
        pell,
        Some(("Odalys Pell", 3, Some(6))),
        "Later and Suddenly fall off"
    );
}

#[test]
fn examples_come_from_different_bodies() {
    let bodies = ["x Wick and Wick", "y Wick"];
    let known: Vec<String> = Vec::new();
    let found = harvest_names(&bodies, &known, 1);
    let wick = found
        .first()
        .map(|name| (name.bodies, name.examples.clone()));
    let (bodies_seen, examples) = wick.unwrap_or_default();
    assert_eq!(bodies_seen, 2, "two bodies");
    let places: Vec<_> = examples.iter().map(|e| (e.body, e.start, e.end)).collect();
    assert_eq!(places, [(0, 2, 6), (1, 2, 6)], "the first of each body");
}

#[test]
fn a_long_manuscript_is_fast() {
    let mut body = String::new();
    for n in 0..15_000 {
        write!(
            body,
            "Then Odalys Pell walked to Saltwick with Wick{}. ",
            n % 50
        )
        .unwrap_or_default();
    }
    let bodies: Vec<&str> = core::iter::repeat_n(body.as_str(), 2).collect();
    let started = Instant::now();
    let found = harvest_names(&bodies, &[], 3);
    let took = started.elapsed();
    assert!(
        found
            .iter()
            .any(|name| name.name == "Odalys Pell" && name.count == 30_000),
        "counted"
    );
    assert!(
        took < Duration::from_secs(5),
        "about 180k words in {took:?}"
    );
}
