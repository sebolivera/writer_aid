//! `inbox.capture`, `inbox.list` and `inbox.file`.

use serde_json::{Value, json};
use wa_api::ApiError;
use wa_domain::PageId;

use super::{at, call, call_at, create, fresh, id_of, ok, titles, write};

#[test]
fn captures_take_their_first_line_and_list_newest_first() {
    let mut ws = fresh();
    let first = ok(
        &mut ws,
        "inbox.capture",
        json!({"text": "fog as memory loss?\nmaybe"}),
    );
    let second = json!({"text": "Maren hums when she lies"});
    call_at(&mut ws, "inbox.capture", second, at(60_000)).unwrap();
    let inbox = ok(&mut ws, "inbox.list", Value::Null);
    let expected = ["Maren hums when she lies", "fog as memory loss?"];
    assert_eq!(titles(&inbox, ""), expected, "newest first");
    assert_eq!(inbox[1]["kind"], "capture", "captures have their own kind");
    let view = ok(&mut ws, "page.get", json!({"id": first}));
    assert_eq!(
        view["page"]["body"], "fog as memory loss?\nmaybe",
        "the body keeps every line"
    );
    let wiki = ok(&mut ws, "wiki.list", Value::Null);
    let in_wiki = wiki
        .as_array()
        .unwrap()
        .iter()
        .any(|group| group["label"] == "Inbox");
    assert!(!in_wiki, "captures stay out of the wiki");
    let blank = call(&mut ws, "inbox.capture", json!({"text": "  \n "}));
    assert!(
        matches!(blank, Err(ApiError::Invalid(_))),
        "a blank capture is refused"
    );
}

#[test]
fn filing_by_append_adds_the_text_and_trashes_the_capture() {
    let mut ws = fresh();
    let scene = id_of(&ws, "Scene 1");
    write(&mut ws, &scene, "Start.");
    let idea = ok(&mut ws, "inbox.capture", json!({"text": "An idea"}));
    let filed = json!({"capture": idea, "target": scene, "mode": "append"});
    assert_eq!(
        ok(&mut ws, "inbox.file", filed),
        Value::Null,
        "filing answers nothing"
    );
    let target = ok(&mut ws, "page.get", json!({"id": scene}));
    assert_eq!(
        target["page"]["body"], "Start.\n\nAn idea",
        "appended after a blank line"
    );
    assert_eq!(
        ok(&mut ws, "inbox.list", Value::Null),
        json!([]),
        "the inbox is empty"
    );
    let empty = create(&mut ws, "note", "Empty", &Value::Null);
    let other = ok(&mut ws, "inbox.capture", json!({"text": "Fresh"}));
    ok(
        &mut ws,
        "inbox.file",
        json!({"capture": other, "target": empty, "mode": "append"}),
    );
    let note = ok(&mut ws, "page.get", json!({"id": empty}));
    assert_eq!(
        note["page"]["body"], "Fresh",
        "an empty page just takes the text"
    );
}

#[test]
fn filing_as_a_child_note_moves_the_capture() {
    let mut ws = fresh();
    let iris = create(&mut ws, "character", "Iris", &Value::Null);
    let idea = ok(&mut ws, "inbox.capture", json!({"text": "She hums"}));
    let filed = json!({"capture": idea, "target": iris, "mode": "as_child_note"});
    ok(&mut ws, "inbox.file", filed);
    let view = ok(&mut ws, "page.get", json!({"id": idea}));
    assert_eq!(view["page"]["meta"]["kind"], "note", "now a note");
    assert_eq!(view["page"]["meta"]["parent"], iris, "under the target");
    assert_eq!(view["crumbs"][0]["title"], "Iris", "the crumbs show it");
    assert_eq!(
        ok(&mut ws, "inbox.list", Value::Null),
        json!([]),
        "out of the inbox"
    );
}

#[test]
fn filing_refuses_what_is_not_a_capture() {
    let mut ws = fresh();
    let scene = id_of(&ws, "Scene 1");
    let idea = ok(&mut ws, "inbox.capture", json!({"text": "An idea"}));
    let cases = [
        json!({"capture": scene, "target": idea, "mode": "append"}),
        json!({"capture": idea, "target": idea, "mode": "append"}),
    ];
    for case in cases {
        let refused = call(&mut ws, "inbox.file", case);
        assert!(
            matches!(refused, Err(ApiError::Invalid(_))),
            "refused: {refused:?}"
        );
    }
    ok(&mut ws, "page.trash", json!({"id": scene}));
    let into_trash = json!({"capture": idea, "target": scene, "mode": "append"});
    let trashed = call(&mut ws, "inbox.file", into_trash);
    assert!(
        matches!(trashed, Err(ApiError::Invalid(_))),
        "the target must be live"
    );
    let unknown = PageId::from_bytes([3; 16]);
    let missing = json!({"capture": idea, "target": unknown, "mode": "append"});
    let answer = call(&mut ws, "inbox.file", missing);
    assert_eq!(answer, Err(ApiError::NotFound), "unknown target");
}
