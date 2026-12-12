//! `dictionary.get/add/clear`: added words on a hidden, encrypted page shared by devices.

use std::collections::BTreeSet;

use serde_json::{Value, json};
use wa_domain::builtin;

use super::{call, fresh, ok, reopened};
use crate::calls::dictionary::{body, parse};

fn add(ws: &mut super::Ws, word: &str) -> Value {
    ok(ws, "dictionary.add", json!({"word": word}))
}

#[test]
fn words_are_kept_on_a_hidden_page_made_on_first_add() {
    let mut ws = fresh();
    assert_eq!(ok(&mut ws, "dictionary.get", json!(null)), json!([]));
    let before = ws.state.pages.len();
    let words = ok(&mut ws, "stats.words", json!(null));
    add(&mut ws, " Vantongeren ");
    add(&mut ws, "Gullmere");
    assert_eq!(
        add(&mut ws, "Gullmere"),
        json!(["Gullmere", "Vantongeren"]),
        "once, sorted"
    );
    assert_eq!(ws.state.pages.len(), before + 1, "one page");
    let mut again = reopened(&ws);
    assert_eq!(
        ok(&mut again, "dictionary.get", json!(null)),
        json!(["Gullmere", "Vantongeren"])
    );
    let wiki = ok(&mut again, "wiki.list", json!(null));
    let kind = json!(builtin::DICTIONARY);
    assert!(
        wiki.as_array()
            .unwrap()
            .iter()
            .all(|group| group["kind"] != kind),
        "not in the wiki"
    );
    let titles = ok(&mut again, "pages.titles", json!(null)).to_string();
    assert!(!titles.contains("Spelling dictionary"), "not a link target");
    let hits = ok(
        &mut again,
        "search.text",
        json!({"query": "Vantongeren", "kinds": [], "limit": 10}),
    );
    assert_eq!(hits, json!([]), "not searchable");
    assert_eq!(
        ok(&mut again, "stats.words", json!(null)),
        words,
        "no words counted"
    );
}

#[test]
fn bad_words_are_refused_and_clear_empties_every_copy() {
    let mut ws = fresh();
    for word in ["", "two\nlines", &"x".repeat(65)] {
        assert!(
            call(&mut ws, "dictionary.add", json!({"word": word})).is_err(),
            "{word:?}"
        );
    }
    add(&mut ws, "Iris");
    assert_eq!(ok(&mut ws, "dictionary.clear", json!(null)), json!([]));
    assert_eq!(
        ok(&mut reopened(&ws), "dictionary.get", json!(null)),
        json!([])
    );
}

#[test]
fn copies_from_two_devices_merge_as_a_union() {
    let mut other = fresh();
    add(&mut other, "Maren");
    let files = ok(
        &mut other,
        "export.backup",
        json!({"scope": {"type": "vault"}}),
    )["files"]
        .clone();
    let mut ws = fresh();
    add(&mut ws, "Iris");
    ok(
        &mut ws,
        "import.files",
        json!({"files": files, "parent": null}),
    );
    assert_eq!(
        ok(&mut ws, "dictionary.get", json!(null)),
        json!(["Iris", "Maren"])
    );
    assert_eq!(add(&mut ws, "Corvin"), json!(["Corvin", "Iris", "Maren"]));
}

#[test]
fn the_body_round_trips_and_ignores_its_header() {
    let words: BTreeSet<String> = ["a’b", "Zoë"].iter().map(|w| (*w).to_owned()).collect();
    assert_eq!(parse(&body(&words)), words);
    assert!(parse("just a header").is_empty());
    assert!(parse(&body(&BTreeSet::new())).is_empty());
}
