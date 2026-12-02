//! `search.titles`, `search.text` and `loose_ends.list`.

use serde_json::{Value, json};

use super::{create, fresh, id_of, ok, seen, write};

#[test]
fn search_titles_matches_titles_and_aliases() {
    let mut ws = fresh();
    let maren = create(&mut ws, "character", "Maren Oyelaran", &Value::Null);
    let meta = json!({"title": "Maren Oyelaran", "status": null, "synopsis": "", "tags": [],
        "aliases": ["Keeper"], "fields": {}});
    let args = seen(&ws, json!({"id": maren, "meta": meta}));
    ok(&mut ws, "page.save_details", args);
    let hits = ok(
        &mut ws,
        "search.titles",
        json!({"query": "kee", "limit": 5}),
    );
    assert_eq!(
        hits[0]["page"]["title"], "Maren Oyelaran",
        "found through the alias"
    );
    assert_eq!(hits[0]["alias"], "Keeper", "the alias is named");
    assert_eq!(
        hits[0]["ranges"],
        json!([[0, 3]]),
        "matched bytes of the alias"
    );
    let one = ok(&mut ws, "search.titles", json!({"query": "s", "limit": 1}));
    assert_eq!(one.as_array().map(Vec::len), Some(1), "limit is respected");
    let none = ok(&mut ws, "search.titles", json!({"query": "", "limit": 5}));
    assert_eq!(none, json!([]), "an empty query finds nothing");
}

#[test]
fn search_text_finds_words_and_filters_kinds() {
    let mut ws = fresh();
    let scene = id_of(&ws, "Scene 1");
    write(&mut ws, &scene, "The lighthouse was dark for forty years.");
    let query = json!({"query": "forty lightho", "kinds": [], "limit": 10});
    let hits = ok(&mut ws, "search.text", query);
    assert_eq!(
        hits[0]["page"]["id"], scene,
        "all words, the last as a prefix"
    );
    let snippet = hits[0]["snippet"].as_str().unwrap();
    assert!(snippet.contains("lighthouse"), "the snippet shows the hit");
    let only = json!({"query": "lighthouse", "kinds": ["character"], "limit": 10});
    assert_eq!(
        ok(&mut ws, "search.text", only),
        json!([]),
        "kinds filter the hits"
    );
    ok(&mut ws, "page.trash", json!({"id": scene}));
    let gone = json!({"query": "lighthouse", "kinds": [], "limit": 10});
    assert_eq!(
        ok(&mut ws, "search.text", gone),
        json!([]),
        "trashed pages are not found"
    );
}

#[test]
fn search_text_sees_link_text_not_ids() {
    let mut ws = fresh();
    let maren = create(&mut ws, "character", "Maren", &Value::Null);
    let id = maren.as_str().unwrap().to_owned();
    let scene = id_of(&ws, "Scene 1");
    write(&mut ws, &scene, &format!("She saw [[@{id}|the keeper]]."));
    let by_id = json!({"query": id, "kinds": [], "limit": 10});
    assert_eq!(
        ok(&mut ws, "search.text", by_id),
        json!([]),
        "ids are not words"
    );
    let by_label = json!({"query": "keeper", "kinds": ["scene"], "limit": 10});
    let hits = ok(&mut ws, "search.text", by_label);
    assert_eq!(
        hits[0]["snippet"], "She saw the keeper.",
        "labels are words"
    );
}

#[test]
fn loose_ends_follow_the_binder_then_titles() {
    let mut ws = fresh();
    let chapter = id_of(&ws, "Chapter 1");
    let first = id_of(&ws, "Scene 1");
    write(&mut ws, &first, "She paid TK coins. %%check the price%%");
    let second = create(&mut ws, "scene", "Scene 2", &chapter);
    write(&mut ws, &second, "TK");
    let note = create(&mut ws, "note", "Names", &Value::Null);
    write(&mut ws, &note, "- TK, chandler");
    ok(&mut ws, "inbox.capture", json!({"text": "TK in the inbox"}));
    let rows = ok(&mut ws, "loose_ends.list", Value::Null);
    let expected = json!([
        {"page": first, "title": "Scene 1", "is_tk": true, "text": "She paid TK coins. %%check the price%%", "offset": 9},
        {"page": first, "title": "Scene 1", "is_tk": false, "text": "check the price", "offset": 19},
        {"page": second, "title": "Scene 2", "is_tk": true, "text": "TK", "offset": 0},
        {"page": note, "title": "Names", "is_tk": true, "text": "- TK, chandler", "offset": 2},
    ]);
    assert_eq!(rows, expected, "manuscript first, captures left out");
}
