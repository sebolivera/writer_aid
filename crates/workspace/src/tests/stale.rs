//! An editor or form opened before something replaced its page never drops what it has
//! not shown, and never makes more than one copy of it, or brings a purged one back.

use serde_json::{Value, json};
use wa_domain::{Page, PageRecord};

use super::{Ws, at, call, call_at, fresh, id_of, ok, pid, reopened, write};

/// Sync brings in a version of "Scene 1", changed by `change`, with any time at all.
fn arrives(ws: &mut Ws, offset: i64, change: impl FnOnce(&mut Page)) {
    let mut theirs = ws.state.pages[&pid(ws, "Scene 1")].clone();
    theirs.meta.updated = at(offset);
    change(&mut theirs);
    ws.apply_page(PageRecord::Live(Box::new(theirs)));
}

fn bodies(ws: &Ws, body: &str) -> usize {
    let pages = ws.state.pages.values();
    pages.filter(|page| page.body == body).count()
}

fn details(title: &str, synopsis: &str) -> Value {
    json!({"title": title, "status": null, "synopsis": synopsis, "tags": [],
        "aliases": [], "fields": {}})
}

fn type_over(ws: &mut Ws, base: &str, body: &str) {
    let scene = id_of(ws, "Scene 1");
    let args = json!({"id": scene, "body": body, "base": base});
    call_at(ws, "page.save_text", args, at(5)).unwrap();
}

#[test]
fn text_the_writer_has_not_seen_is_kept_once_whatever_the_clocks_say() {
    for offset in [-60_000, 0, 60_000] {
        let mut ws = fresh();
        let scene = id_of(&ws, "Scene 1");
        write(&mut ws, &scene, "Mine.");
        arrives(&mut ws, offset, |page| page.body = "Theirs.".to_owned());
        let mut shown = "Mine.".to_owned();
        for key in ["a", "b", "c"] {
            let next = format!("{shown}{key}");
            type_over(&mut ws, &shown, &next);
            shown = next;
        }
        assert_eq!(bodies(&ws, "Theirs."), 1, "clock {offset} ms off");
        assert_eq!(bodies(&ws, "Mine.abc"), 1, "the editor's text is saved");
        assert_eq!(ws.state.pages.len(), 13, "one copy for all keystrokes");
        assert_eq!(ws.take_copies().len(), 1, "which the app hears about");
    }
}

#[test]
fn a_missing_base_keeps_the_text_it_replaces() {
    let mut ws = fresh();
    let scene = id_of(&ws, "Scene 1");
    write(&mut ws, &scene, "Never seen.");
    ok(
        &mut ws,
        "page.save_text",
        json!({"id": scene, "body": "New."}),
    );
    assert_eq!(bodies(&ws, "Never seen."), 1, "kept");
    assert_eq!(bodies(&ws, "New."), 1, "saved");
}

#[test]
fn a_lock_or_a_details_change_in_between_never_hides_a_synced_text() {
    for lock in [false, true] {
        let mut ws = fresh();
        let scene = id_of(&ws, "Scene 1");
        write(&mut ws, &scene, "Mine.");
        arrives(&mut ws, 0, |page| page.body = "Theirs.".to_owned());
        if lock {
            let synced = ws.state.pages[&pid(&ws, "Scene 1")].clone();
            ws.store_mut().pages.insert(synced.id, synced);
            let store = core::mem::take(ws.store_mut());
            ws = reopened(&Ws::open(store.loaded(), super::me(), String::new(), store));
        }
        let meta = json!({"id": scene, "meta": details("Scene 1", "New"),
            "base": details("Scene 1", "")});
        call(&mut ws, "page.save_details", meta).unwrap();
        let synced = ws.state.pages[&pid(&ws, "Scene 1")].clone();
        ws.store_mut().pages.insert(synced.id, synced);
        type_over(&mut ws, "Mine.", "Mine, longer.");
        assert_eq!(bodies(&ws, "Theirs."), 1, "kept (lock: {lock})");
    }
}

#[test]
fn a_save_that_fails_after_its_copy_never_makes_a_second_copy() {
    let mut ws = fresh();
    let scene = id_of(&ws, "Scene 1");
    write(&mut ws, &scene, "Mine.");
    arrives(&mut ws, 0, |page| page.body = "Theirs.".to_owned());
    let id = pid(&ws, "Scene 1");
    let synced = ws.state.pages[&id].clone();
    ws.store_mut().pages.insert(id, synced);
    ws.store_mut().accept_only = Some(1);
    let args = json!({"id": scene, "body": "Mine!", "base": "Mine."});
    call(&mut ws, "page.save_text", args.clone()).unwrap_err();
    assert_eq!(
        bodies(&ws, "Theirs."),
        2,
        "the copy is there, the page waits"
    );
    ws.store_mut().accept_only = None;
    call(&mut ws, "page.save_text", args).unwrap();
    assert_eq!(bodies(&ws, "Theirs."), 1, "the same copy was used");
}

#[test]
fn a_text_is_saved_even_if_its_words_cannot_be_counted() {
    let mut ws = fresh();
    let scene = id_of(&ws, "Scene 1");
    ws.store_mut().accept_only = Some(1);
    let args = json!({"id": scene, "body": "Two words.", "base": ""});
    let saved = call(&mut ws, "page.save_text", args);
    assert!(saved.is_ok(), "an error would make the next save stale");
}

#[test]
fn a_form_changes_only_what_the_writer_changed() {
    let mut ws = fresh();
    let scene = id_of(&ws, "Scene 1");
    arrives(&mut ws, 1, |page| {
        page.meta.synopsis = "Theirs".to_owned();
        page.meta.tags = vec!["synced".to_owned()];
    });
    let mut meta = details("Scene 1", "");
    meta["fields"] = json!({"mood": {"type": "text", "value": "grim"}});
    let args = json!({"id": scene, "meta": meta, "base": details("Scene 1", "")});
    ok(&mut ws, "page.save_details", args);
    let page = &ws.state.pages[&pid(&ws, "Scene 1")];
    assert_eq!(page.meta.synopsis, "Theirs", "kept in place");
    assert_eq!(page.meta.tags, ["synced"], "kept in place");
    assert_eq!(page.meta.fields.len(), 1, "the change is saved");
    assert_eq!(ws.state.pages.len(), 12, "without a copy");
}

#[test]
fn a_value_changed_on_both_sides_is_kept_as_one_copy() {
    let mut ws = fresh();
    let scene = id_of(&ws, "Scene 1");
    arrives(&mut ws, 1, |page| page.meta.synopsis = "Theirs".to_owned());
    let id = pid(&ws, "Scene 1");
    let synced = ws.state.pages[&id].clone();
    ws.store_mut().pages.insert(id, synced);
    for (base, synopsis) in [("", "Mine"), ("Mine", "Mine, again")] {
        let args = json!({"id": scene, "meta": details("Scene 1", synopsis),
            "base": details("Scene 1", base)});
        ok(&mut ws, "page.save_details", args);
    }
    assert_eq!(ws.state.pages[&id].meta.synopsis, "Mine, again", "saved");
    let copy = &ws.state.pages[&pid(&ws, "Scene 1 (conflict copy)")];
    assert_eq!(copy.meta.synopsis, "Theirs", "kept");
    assert_eq!(ws.state.pages.len(), 13, "once");
}

#[test]
fn a_save_to_a_page_purged_elsewhere_goes_into_one_page_tagged_conflict() {
    let mut ws = fresh();
    let scene = id_of(&ws, "Scene 1");
    let id = pid(&ws, "Scene 1");
    let gone = wa_domain::Tombstone {
        id,
        deleted: at(1),
        extra: wa_domain::Extra::new(),
    };
    ws.apply_page(PageRecord::Gone(Box::new(gone)));
    let args = json!({"id": scene, "body": "Typed after the purge.", "base": ""});
    let saved = call_at(&mut ws, "page.save_text", args.clone(), at(5)).unwrap();
    let rescue = saved["moved_to"].as_str().unwrap().to_owned();
    let again = call_at(&mut ws, "page.save_text", args, at(6)).unwrap();
    assert_eq!(again["moved_to"], json!(rescue), "a retry finds it");
    let page = call(&mut ws, "page.get", json!({"id": rescue})).unwrap()["page"].clone();
    assert_eq!(page["body"], "Typed after the purge.");
    assert_eq!(
        page["meta"]["title"], "Scene 1 (conflict copy)",
        "named after the page"
    );
    assert!(
        page["meta"]["tags"]
            .as_array()
            .unwrap()
            .contains(&json!("conflict"))
    );
    let form = details("Scene 1 (conflict copy)", "A synopsis typed later.");
    let form = json!({"id": scene, "meta": form, "base": details("Scene 1", "")});
    ok(&mut ws, "page.save_details", form);
    assert_eq!(bodies(&ws, "Typed after the purge."), 1, "still one page");
    assert_eq!(ws.take_copies().len(), 1, "which the app hears about");
}

#[test]
fn a_purged_copy_is_never_brought_back_when_the_same_version_is_kept_again() {
    let mut ws = fresh();
    arrives(&mut ws, 0, |page| page.body = "Theirs.".to_owned());
    let theirs = ws.state.pages[&pid(&ws, "Scene 1")].clone();
    ws.store_mut().pages.insert(theirs.id, theirs.clone());
    type_over(&mut ws, "Never seen.", "Mine.");
    let first = ws.take_copies();
    assert_eq!(first.len(), 1, "one copy");
    let copy = json!(first[0]);
    ok(&mut ws, "page.trash", json!({"id": copy}));
    ok(&mut ws, "page.purge", json!({"id": copy}));
    ws.store_mut().pages.insert(theirs.id, theirs.clone());
    ws.apply_page(PageRecord::Live(Box::new(theirs)));
    type_over(&mut ws, "Never seen either.", "Mine again.");
    let second = ws.take_copies();
    assert_eq!(second.len(), 1, "a new copy");
    assert!(second[0] != first[0], "under a new id");
    assert!(
        call(&mut ws, "page.get", json!({"id": copy})).is_err(),
        "the purged one stays gone"
    );
    assert_eq!(bodies(&ws, "Theirs."), 1, "kept once");
}
