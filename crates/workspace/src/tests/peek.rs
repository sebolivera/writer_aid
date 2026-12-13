//! `page.peek`: the link peek card's title, kind, summary or first lines, trash and gone pages.

use serde_json::{Value, json};
use wa_api::ApiError;

use super::{call, create, fresh, id_of, ok, seen, write};

#[test]
fn peek_shows_the_first_lines_as_plain_words() {
    let mut ws = fresh();
    let chapter = id_of(&ws, "Chapter 1");
    let iris = create(&mut ws, "note", "Iris", &Value::Null);
    let scene = create(&mut ws, "scene", "Fog", &chapter);
    let body = "# Fog\n\n---\n> *Fog* on **glass**, %%fix%% and [[Iris|her]] lamp.\n\n- one\n- two";
    write(&mut ws, &scene, body);
    let peek = ok(&mut ws, "page.peek", json!({"id": scene}));
    assert_eq!(peek["title"], "Fog", "title");
    assert_eq!(peek["kind"], "scene", "kind");
    assert_eq!(peek["trashed"], false, "live");
    assert_eq!(peek["summary"], "", "no synopsis");
    assert_eq!(
        peek["excerpt"], "Fog on glass,  and her lamp. one",
        "two lines of prose, markup and comments gone"
    );
    let empty = ok(&mut ws, "page.peek", json!({"id": iris}));
    assert_eq!(empty["excerpt"], "", "an empty page");
}

#[test]
fn peek_prefers_the_synopsis_and_tells_trash_and_gone() {
    let mut ws = fresh();
    let note = create(&mut ws, "note", "Tides", &Value::Null);
    write(&mut ws, &note, "Long text the card does not need.");
    let meta = json!({"title": "Tides", "status": null, "synopsis": "When the causeway opens.",
        "tags": [], "aliases": [], "fields": {}});
    let args = seen(&ws, json!({"id": note, "meta": meta}));
    ok(&mut ws, "page.save_details", args);
    ok(&mut ws, "page.trash", json!({"id": note}));
    let peek = ok(&mut ws, "page.peek", json!({"id": note}));
    assert_eq!(peek["summary"], "When the causeway opens.", "synopsis");
    assert_eq!(peek["excerpt"], "", "no excerpt with a summary");
    assert_eq!(peek["trashed"], true, "in the trash");
    ok(&mut ws, "page.purge", json!({"id": note}));
    let gone = call(&mut ws, "page.peek", json!({"id": note}));
    assert_eq!(gone, Err(ApiError::NotFound), "purged");
}
