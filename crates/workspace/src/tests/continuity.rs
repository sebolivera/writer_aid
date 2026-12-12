//! `continuity.list`: each rule, and no finding where none is due.

use serde_json::{Value, json};
use wa_api::EditableMeta;
use wa_domain::PageId;

use super::{Ws, create, fresh, id_of, ok, seen, write};

pub(super) fn findings(ws: &mut Ws) -> Vec<Value> {
    let found = ok(ws, "continuity.list", json!(null));
    found.as_array().unwrap().clone()
}

/// `(page title, other title or "")` of every finding of `kind`.
pub(super) fn of(ws: &mut Ws, kind: &str) -> Vec<(String, String)> {
    findings(ws)
        .iter()
        .filter(|found| found["kind"] == kind)
        .map(|found| {
            let other = found["other"]["title"].as_str().unwrap_or_default();
            (
                found["page"]["title"].as_str().unwrap().to_owned(),
                other.to_owned(),
            )
        })
        .collect()
}

pub(super) fn pair(page: &str, other: &str) -> (String, String) {
    (page.to_owned(), other.to_owned())
}

/// Changes a page's details as a writer who has seen it.
fn details(ws: &mut Ws, id: &Value, change: impl FnOnce(&mut EditableMeta)) {
    let page = &ws.state.pages[&serde_json::from_value::<PageId>(id.clone()).unwrap()];
    let mut meta = EditableMeta::of(&page.meta);
    change(&mut meta);
    let args = seen(ws, json!({"id": id, "meta": meta}));
    ok(ws, "page.save_details", args);
}

/// Dates a page: `start` (with a time of day, or "") to `end`.
fn date(ws: &mut Ws, id: &Value, start: i64, time: &str, end: Option<i64>) {
    let mut date = json!({"start": {"day": start, "time": time}});
    if let Some(end) = end {
        date["end"] = json!({"day": end});
    }
    details(ws, id, |meta| {
        meta.story_date = serde_json::from_value(date).ok();
    });
}

/// A scene at the end of "Chapter 1", dated `day` when given.
fn scene(ws: &mut Ws, title: &str, day: Option<i64>, body: &str) -> Value {
    let chapter = id_of(ws, "Chapter 1");
    let id = create(ws, "scene", title, &chapter);
    write(ws, &id, body);
    if let Some(day) = day {
        date(ws, &id, day, "", None);
    }
    id
}

#[test]
fn a_new_vault_has_no_findings() {
    let mut ws = fresh();
    scene(&mut ws, "Undated too", None, "Plain [[Scene 1]] link.");
    assert_eq!(
        findings(&mut ws),
        Vec::<Value>::new(),
        "no dates used, links fine"
    );
}

#[test]
fn links_to_nothing_the_trash_or_a_copy_are_found() {
    let mut ws = fresh();
    let gone = create(&mut ws, "note", "Gone", &Value::Null);
    ok(&mut ws, "page.trash", json!({"id": gone}));
    let copy = create(&mut ws, "note", "Copy", &Value::Null);
    details(&mut ws, &copy, |meta| {
        meta.tags = vec!["conflict".to_owned()];
    });
    let body = format!(
        "[[Nowhere]] [[Scene 1]] [[@{}|old]] [[copy]]",
        gone.as_str().unwrap()
    );
    let id = scene(&mut ws, "Links", None, &body);
    write(&mut ws, &copy, "[[Nowhere]] in a copy is not checked");
    let found = findings(&mut ws);
    let why: Vec<(&str, &str, u64)> = found
        .iter()
        .map(|it| {
            (
                it["why"].as_str().unwrap(),
                it["name"].as_str().unwrap(),
                it["at"].as_u64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        why,
        vec![
            ("no_page", "Nowhere", 0),
            ("trashed", "old", 24),
            ("conflict_copy", "copy", 60)
        ],
        "the Scene 1 link is fine"
    );
    assert!(
        found
            .iter()
            .all(|it| it["page"]["id"] == id && it["severity"] == "check")
    );
    assert_eq!(found[1]["other"]["title"], "Gone");
    assert_eq!(found[0]["excerpt"]["found"], "Nowhere");
}

#[test]
fn undated_scenes_count_only_once_a_scene_is_dated() {
    let mut ws = fresh();
    scene(&mut ws, "Later", None, "");
    assert!(of(&mut ws, "undated").is_empty(), "no dates in use");
    scene(&mut ws, "Dated", Some(4), "");
    assert_eq!(
        of(&mut ws, "undated"),
        vec![pair("Scene 1", ""), pair("Later", "")]
    );
    let chapter = id_of(&ws, "Chapter 1");
    date(&mut ws, &chapter, 1, "", None);
    assert_eq!(
        of(&mut ws, "undated").len(),
        2,
        "a dated chapter is not a scene"
    );
    assert_eq!(findings(&mut ws)[0]["severity"], "info");
}

#[test]
fn a_character_named_outside_their_life_is_a_check() {
    let mut ws = fresh();
    let thessaly = create(&mut ws, "character", "Thessaly Brandt", &Value::Null);
    details(&mut ws, &thessaly, |meta| {
        meta.aliases = vec!["the Registrar".to_owned()];
    });
    date(&mut ws, &thessaly, 10, "", Some(100));
    let alive = create(&mut ws, "character", "Corvin", &Value::Null);
    date(&mut ws, &alive, 0, "", None);
    scene(&mut ws, "Alive", Some(50), "Thessaly Brandt signs.");
    scene(&mut ws, "Death day", Some(100), "The Registrar falls.");
    scene(&mut ws, "Silent", Some(150), "Nobody here. Corvin waits.");
    scene(&mut ws, "Grave", Some(150), "Corvin recalls the Registrar.");
    let link = format!("Before: [[@{}|her]].", thessaly.as_str().unwrap());
    scene(&mut ws, "Cradle", Some(3), &link);
    assert_eq!(
        of(&mut ws, "after_death"),
        vec![pair("Grave", "Thessaly Brandt")]
    );
    assert_eq!(
        of(&mut ws, "before_birth"),
        vec![pair("Cradle", "Thessaly Brandt")]
    );
    let found = findings(&mut ws);
    let grave = found.iter().find(|it| it["kind"] == "after_death").unwrap();
    assert_eq!(grave["at"], 15, "at the name");
    assert_eq!(grave["excerpt"]["found"], "the Registrar");
    assert_eq!(
        (grave["when"].as_str(), grave["other_when"].as_str()),
        (Some("Day 151"), Some("Day 101"))
    );
    assert_eq!(grave["severity"], "check");
}

#[test]
fn a_scene_dated_before_the_one_before_is_info_unless_a_flashback() {
    let mut ws = fresh();
    scene(&mut ws, "A", Some(10), "");
    scene(&mut ws, "B", Some(20), "");
    scene(&mut ws, "C", Some(15), "");
    let back = scene(&mut ws, "Memory", Some(2), "");
    details(&mut ws, &back, |meta| {
        meta.tags = vec!["Flashback".to_owned()];
    });
    scene(&mut ws, "D", Some(16), "");
    let evening = scene(&mut ws, "E", None, "");
    date(&mut ws, &evening, 16, "evening", None);
    let dawn = scene(&mut ws, "G", None, "");
    date(&mut ws, &dawn, 16, "dawn", None);
    scene(&mut ws, "F", Some(16), "");
    let found = of(&mut ws, "out_of_order");
    assert_eq!(
        found,
        vec![pair("C", "B"), pair("G", "E")],
        "untimed F is not"
    );
}
