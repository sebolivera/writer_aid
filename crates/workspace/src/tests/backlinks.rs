//! `page.get` backlinks: body links, title and alias links, link fields, context.

use serde_json::{Value, json};

use super::{create, fresh, id_of, ok, set_meta, write};

#[test]
fn get_shows_template_crumbs_and_backlinks() {
    let mut ws = fresh();
    let maren = create(&mut ws, "character", "Maren Oyelaran", &Value::Null);
    set_meta(&mut ws, &maren, "Maren Oyelaran", &["Keeper"], &json!({}));
    let id = maren.as_str().unwrap();
    let scene = id_of(&ws, "Scene 1");
    let lines = format!("She met [[@{id}|Maren]] at dawn.\nLater the [[keeper]] spoke.");
    write(&mut ws, &scene, &lines);
    let note = create(&mut ws, "note", "Ideas", &Value::Null);
    write(
        &mut ws,
        &note,
        "Ask the [[Keeper|old woman]] about the glass.",
    );
    let place = create(&mut ws, "place", "Archive", &Value::Null);
    let people = json!({"people": {"type": "links", "value": [maren]}});
    set_meta(&mut ws, &place, "Archive", &[], &people);
    let view = ok(&mut ws, "page.get", json!({"id": maren}));
    let contexts: Vec<(&str, &str)> = view["backlinks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|link| {
            (
                link["from"]["title"].as_str().unwrap(),
                link["context"].as_str().unwrap(),
            )
        })
        .collect();
    let expected = [
        ("Archive", "Notable people"),
        ("Ideas", "Ask the old woman about the glass."),
        ("Scene 1", "She met Maren at dawn."),
    ];
    assert_eq!(
        contexts, expected,
        "body links, title links and link fields"
    );
    assert_eq!(view["template"]["kind"], "character", "the kind's template");
    assert_eq!(view["crumbs"], json!([]), "a top-level page has no crumbs");
}

#[test]
fn backlink_context_is_a_window_around_the_link() {
    let mut ws = fresh();
    let iris = create(&mut ws, "character", "Iris", &Value::Null);
    let scene = id_of(&ws, "Scene 1");
    let before = "word ".repeat(30);
    let after = "more ".repeat(40);
    write(
        &mut ws,
        &scene,
        &format!("First line.\n{before}[[Iris]] {after}\nLast line."),
    );
    let view = ok(&mut ws, "page.get", json!({"id": iris}));
    let context = view["backlinks"][0]["context"].as_str().unwrap();
    assert!(
        context.starts_with("…word") && context.ends_with("more…"),
        "{context:?}"
    );
    assert!(
        context.contains("word Iris more"),
        "the link sits in its line: {context:?}"
    );
    assert_eq!(
        context.chars().count(),
        166,
        "60 before, the link, 100 after: {context:?}"
    );
}
