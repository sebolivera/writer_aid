//! `page.appearances`, `mentions.link` and `names.harvest`.

use serde_json::{Value, json};
use wa_api::ApiError;

use super::{call, create, fresh, id_of, ok, set_meta, write};

/// A vault with Maren (alias "the keeper"), two scenes and a note naming her.
fn world() -> (super::Ws, Value, Value, Value) {
    let mut ws = fresh();
    let maren = create(&mut ws, "character", "Maren", &Value::Null);
    set_meta(&mut ws, &maren, "Maren", &["the keeper"], &json!({}));
    let id = maren.as_str().unwrap();
    let one = id_of(&ws, "Scene 1");
    let chapter = id_of(&ws, "Chapter 1");
    write(
        &mut ws,
        &one,
        &format!("[[@{id}]] waits.\nThe keeper's lamp. Maren-like, not Marena."),
    );
    let two = create(&mut ws, "scene", "Scene 2", &chapter);
    write(&mut ws, &two, "Nobody here.");
    let three = create(&mut ws, "scene", "Scene 3", &chapter);
    write(&mut ws, &three, "Then Maren spoke to Maren’s cat.");
    let note = create(&mut ws, "note", "Ideas", &Value::Null);
    write(&mut ws, &note, "Maren is tired.");
    (ws, maren, one, three)
}

fn spots(appearance: &Value) -> Vec<(u64, bool, String)> {
    appearance["spots"]
        .as_array()
        .unwrap()
        .iter()
        .map(|spot| {
            let excerpt = &spot["excerpt"];
            let text = format!(
                "{}[{}]{}",
                excerpt["before"].as_str().unwrap(),
                excerpt["found"].as_str().unwrap(),
                excerpt["after"].as_str().unwrap()
            );
            (
                spot["at"].as_u64().unwrap(),
                spot["linked"].as_bool().unwrap(),
                text,
            )
        })
        .collect()
}

#[test]
fn appearances_list_scenes_in_binder_order() {
    let (mut ws, maren, _, _) = world();
    let found = ok(&mut ws, "page.appearances", json!({"id": maren}));
    let rows = found.as_array().unwrap();
    let titles: Vec<&str> = rows
        .iter()
        .map(|row| row["scene"]["title"].as_str().unwrap())
        .collect();
    assert_eq!(
        titles,
        ["Scene 1", "Scene 3"],
        "scenes only, in binder order"
    );
    let one = rows.first().unwrap();
    assert_eq!(
        (one["linked"].as_u64(), one["unlinked"].as_u64()),
        (Some(1), Some(1)),
        "a link and an alias"
    );
    let spots_one = spots(one);
    assert_eq!(
        spots_one.first().map(|s| (s.0, s.1)),
        Some((0, true)),
        "the link first"
    );
    assert_eq!(
        spots_one.get(1).map(|s| (s.1, s.2.as_str())),
        Some((false, "[The keeper]'s lamp. Maren-like, not Marena.")),
        "plain, by line"
    );
    let three = &found[1];
    assert_eq!(three["unlinked"], 2, "possessive counts, nothing else");
}

#[test]
fn linking_one_mention_saves_and_can_be_undone() {
    let (mut ws, maren, _, three) = world();
    let id = maren.as_str().unwrap();
    let at = "Then Maren spoke to ".len();
    let linked = ok(
        &mut ws,
        "mentions.link",
        json!({"scene": three, "target": maren, "at": at}),
    );
    let after = format!("Then Maren spoke to [[@{id}|Maren’s]] cat.");
    assert_eq!(linked["count"], 1, "one mention");
    assert_eq!(
        linked["after"],
        json!(after),
        "that one only, prose unchanged"
    );
    let view = ok(&mut ws, "page.get", json!({"id": three}));
    assert_eq!(view["page"]["body"], json!(after), "saved");
    assert_eq!(view["words"], 6, "same words");
    let stale = call(
        &mut ws,
        "mentions.link",
        json!({"scene": three, "target": maren, "at": at}),
    );
    assert_eq!(
        stale,
        Err(ApiError::NotFound),
        "a spot that moved is not guessed"
    );
    let undo = json!({"id": three, "body": linked["before"], "base": linked["after"]});
    ok(&mut ws, "page.save_text", undo);
    let undone = ok(&mut ws, "page.get", json!({"id": three}));
    assert_eq!(
        undone["page"]["body"], "Then Maren spoke to Maren’s cat.",
        "undone by a normal save"
    );
    let pages = ws
        .state
        .pages
        .values()
        .filter(|page| page.meta.tags.iter().any(|tag| tag == "conflict"))
        .count();
    assert_eq!(pages, 0, "no conflict copy");
}

#[test]
fn linking_all_mentions_in_a_scene() {
    let (mut ws, maren, one, _) = world();
    let id = maren.as_str().unwrap();
    let linked = ok(
        &mut ws,
        "mentions.link",
        json!({"scene": one, "target": maren, "at": null}),
    );
    assert_eq!(linked["count"], 1, "the alias; the link stays");
    let body = format!("[[@{id}]] waits.\n[[@{id}|The keeper's]] lamp. Maren-like, not Marena.");
    assert_eq!(linked["after"], json!(body), "every plain mention");
    let found = ok(&mut ws, "page.appearances", json!({"id": maren}));
    assert_eq!(found[0]["linked"], 2, "both are links now");
    assert_eq!(found[0]["unlinked"], 0, "none left");
    let again = call(
        &mut ws,
        "mentions.link",
        json!({"scene": one, "target": maren, "at": null}),
    );
    assert_eq!(again, Err(ApiError::NotFound), "nothing left to link");
    let itself = call(
        &mut ws,
        "mentions.link",
        json!({"scene": maren, "target": maren, "at": null}),
    );
    assert!(
        matches!(itself, Err(ApiError::Invalid(_))),
        "a page never links itself"
    );
}

#[test]
fn harvest_finds_names_without_pages() {
    let (mut ws, _, one, three) = world();
    write(
        &mut ws,
        &one,
        "Odalys Pell came. She saw Odalys Pell and Wick. %%private%% Maren left.",
    );
    write(
        &mut ws,
        &three,
        "Later Odalys Pell sang for Wick.\n# Heading Heading Heading",
    );
    let found = ok(&mut ws, "names.harvest", json!({"min": 2}));
    let names: Vec<(&str, u64, u64)> = found
        .as_array()
        .unwrap()
        .iter()
        .map(|name| {
            (
                name["name"].as_str().unwrap(),
                name["count"].as_u64().unwrap(),
                name["scenes"].as_u64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        names,
        [("Odalys Pell", 3, 2), ("Wick", 2, 2)],
        "Maren has a page, notes are not read"
    );
    let example = &found[0]["examples"][1];
    assert_eq!(
        example["title"], "Scene 3",
        "an example from the second scene"
    );
    assert_eq!(
        example["excerpt"]["found"], "Odalys Pell",
        "with its excerpt"
    );
    let wick = &found[1]["examples"][0]["excerpt"];
    assert_eq!(
        wick["after"], ". Maren left.",
        "comments never show in examples"
    );
    create(&mut ws, "place", "Wick", &Value::Null);
    let after = ok(&mut ws, "names.harvest", json!({"min": 2}));
    assert_eq!(
        after.as_array().map(Vec::len),
        Some(1),
        "a new page takes its name off"
    );
}

#[test]
fn snippets_never_show_part_of_a_comment() {
    let (mut ws, maren, _, three) = world();
    let note = "private ".repeat(30);
    let body = format!("Rain. %%{note}%% Maren waits. %%{note}%% She stays.");
    write(&mut ws, &three, &body);
    let found = ok(&mut ws, "page.appearances", json!({"id": maren}));
    let spot = &found[1]["spots"][0]["excerpt"];
    assert_eq!(spot["found"], "Maren", "the mention");
    assert_eq!(
        spot["before"], "Rain. ",
        "a comment ending in the window is gone"
    );
    assert_eq!(
        spot["after"], " waits. She stays.",
        "a comment running past the window is gone"
    );
}
