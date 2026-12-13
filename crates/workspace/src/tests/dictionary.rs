//! `dictionary.get/add/clear`: added words on a hidden, encrypted page shared by devices.

use serde_json::{Value, json};
use wa_domain::builtin;

use super::{at, call, call_at, fresh, ok, reopened};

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

/// A plain-text backup of a vault whose dictionary holds `words`, each added at `when`.
fn backup_with(words: &[(&str, i64)]) -> Value {
    let mut other = fresh();
    for (word, when) in words {
        call_at(
            &mut other,
            "dictionary.add",
            json!({"word": word}),
            at(*when),
        )
        .unwrap();
    }
    ok(
        &mut other,
        "export.backup",
        json!({"scope": {"type": "vault"}}),
    )["files"]
        .clone()
}

fn import(ws: &mut super::Ws, files: &Value) {
    ok(ws, "import.files", json!({"files": files, "parent": null}));
}

fn live_dictionaries(ws: &super::Ws) -> usize {
    let kind = builtin::DICTIONARY;
    let live = |page: &&wa_domain::Page| page.meta.trashed.is_none();
    ws.state
        .pages
        .values()
        .filter(live)
        .filter(|page| page.meta.kind.as_str() == kind)
        .count()
}

#[test]
fn a_stale_copy_after_a_clear_keeps_only_its_new_words_and_clear_tidies_copies() {
    let mut ws = fresh();
    call_at(&mut ws, "dictionary.add", json!({"word": "Old"}), at(0)).unwrap();
    call_at(&mut ws, "dictionary.clear", json!(null), at(1_000)).unwrap();
    import(&mut ws, &backup_with(&[("Old", 0), ("New", 2_000)]));
    assert_eq!(live_dictionaries(&ws), 2, "the stale copy");
    assert_eq!(ok(&mut ws, "dictionary.get", json!(null)), json!(["New"]));
    call_at(&mut ws, "dictionary.clear", json!(null), at(3_000)).unwrap();
    assert_eq!(
        live_dictionaries(&ws),
        1,
        "copies trashed, none left hidden"
    );
    import(&mut ws, &backup_with(&[("New", 2_000), ("Newer", 4_000)]));
    assert_eq!(
        ok(&mut ws, "dictionary.get", json!(null)),
        json!(["Newer"]),
        "two clears"
    );
}

#[test]
fn an_old_backup_imported_after_a_clear_brings_nothing_back() {
    let old = backup_with(&[("Iris", 0), ("Maren", 10)]);
    let mut ws = fresh();
    call_at(&mut ws, "dictionary.add", json!({"word": "Iris"}), at(0)).unwrap();
    call_at(&mut ws, "dictionary.clear", json!(null), at(1_000)).unwrap();
    import(&mut ws, &old);
    assert_eq!(ok(&mut ws, "dictionary.get", json!(null)), json!([]));
    assert_eq!(
        add(&mut ws, "Corvin"),
        json!(["Corvin"]),
        "added after the clear"
    );
    assert_eq!(
        ok(&mut reopened(&ws), "dictionary.get", json!(null)),
        json!(["Corvin"])
    );
}
