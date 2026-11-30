//! `page.save_body` and `page.save_meta`.

use serde_json::json;
use wa_domain::PageRecord;

use super::{NOW, at, call_at, fresh, id_of, ok, pid, titles, write};

#[test]
fn save_body_counts_new_words_for_today() {
    let mut ws = fresh();
    let scene = id_of(&ws, "Scene 1");
    let saved = write(&mut ws, &scene, "One two three.");
    assert_eq!(
        saved,
        json!({"words": 3, "updated": NOW.millis()}),
        "count and time"
    );
    let writes = ws.store().writes;
    assert_eq!(
        write(&mut ws, &scene, "One two three."),
        saved,
        "same body, same answer"
    );
    assert_eq!(
        ws.store().writes,
        writes,
        "an unchanged body is not written again"
    );
    write(&mut ws, &scene, "One.");
    write(&mut ws, &scene, "One two three four five.");
    let week = ok(&mut ws, "stats.week", json!({"utc_offset_minutes": 0}));
    assert_eq!(
        week["words_today"], 7,
        "3 written, then 4 more after cutting"
    );
}

#[test]
fn save_meta_replaces_editable_fields() {
    let mut ws = fresh();
    let scene = id_of(&ws, "Scene 1");
    write(&mut ws, &scene, "Four words right here.");
    let fields = json!({"mood": {"type": "text", "value": "grim"}});
    let meta = json!({"title": "Arrival", "status": "draft", "synopsis": "She comes.",
        "tags": ["opening"], "aliases": ["The start"], "fields": fields});
    let saved = ok(
        &mut ws,
        "page.save_meta",
        json!({"id": scene, "meta": meta}),
    );
    assert_eq!(
        saved,
        json!({"words": 4, "updated": NOW.millis()}),
        "words unchanged"
    );
    let writes = ws.store().writes;
    ok(
        &mut ws,
        "page.save_meta",
        json!({"id": scene, "meta": meta}),
    );
    assert_eq!(
        ws.store().writes,
        writes,
        "unchanged metadata is not written again"
    );
    let view = ok(&mut ws, "page.get", json!({"id": scene}));
    assert_eq!(view["page"]["meta"]["title"], "Arrival", "title replaced");
    assert_eq!(view["page"]["meta"]["fields"], fields, "fields replaced");
    let hits = ok(
        &mut ws,
        "search.titles",
        json!({"query": "the start", "limit": 5}),
    );
    assert_eq!(
        hits[0]["alias"], "The start",
        "aliases are searchable at once"
    );
}

#[test]
fn a_stale_save_keeps_the_synced_version_as_a_conflict_copy() {
    let mut ws = fresh();
    let scene = id_of(&ws, "Scene 1");
    let base = write(&mut ws, &scene, "Mine.")["updated"].clone();
    let mut theirs = ws.state.pages[&pid(&ws, "Scene 1")].clone();
    theirs.body = "Theirs.".to_owned();
    theirs.meta.updated = at(1);
    ws.apply_page(PageRecord::Live(Box::new(theirs)));
    let args = json!({"id": scene, "body": "Mine, longer.", "base": base});
    let saved = call_at(&mut ws, "page.save_body", args, at(2)).unwrap();
    let view = ok(&mut ws, "page.get", json!({"id": scene}));
    assert_eq!(
        view["page"]["body"], "Mine, longer.",
        "the editor's text is saved"
    );
    let tree = ok(&mut ws, "binder.tree", serde_json::Value::Null);
    let scenes = titles(&tree[0]["children"][0]["children"], "page");
    assert_eq!(
        scenes,
        ["Scene 1", "Scene 1 (conflict copy)"],
        "the synced text is kept"
    );
    let copy = pid(&ws, "Scene 1 (conflict copy)");
    assert_eq!(
        ws.state.pages[&copy].body, "Theirs.",
        "with the synced body"
    );
    let again = json!({"id": scene, "body": "Mine, again.", "base": saved["updated"]});
    call_at(&mut ws, "page.save_body", again, at(3)).unwrap();
    assert_eq!(
        ws.state.pages.len(),
        13,
        "a fresh base makes no second copy"
    );
}

#[test]
fn local_changes_after_the_base_are_not_conflicts() {
    let mut ws = fresh();
    let scene = id_of(&ws, "Scene 1");
    let base = write(&mut ws, &scene, "Mine.")["updated"].clone();
    let meta = json!({"title": "Scene 1", "status": "draft", "synopsis": "", "tags": [],
        "aliases": [], "fields": {}});
    call_at(
        &mut ws,
        "page.save_meta",
        json!({"id": scene, "meta": meta}),
        at(1),
    )
    .unwrap();
    let args = json!({"id": scene, "body": "Mine, longer.", "base": base});
    call_at(&mut ws, "page.save_body", args, at(2)).unwrap();
    assert_eq!(ws.state.pages.len(), 12, "no conflict copy");
}
