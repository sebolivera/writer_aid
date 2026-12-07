//! `stats.week`, `stats.words`, `bridge.get`, `bridge.set`, `bridge.last_open`, `export.markdown`, `export.compile`.

use std::collections::BTreeMap;

use serde_json::{Value, json};
use wa_api::ApiError;
use wa_domain::{BridgeNote, DayKey, DeviceId, DeviceState, PageId};

use super::{DAY, NOW, at, call, call_at, fresh, id_of, me, ok, write};

fn phone(days: &[(i32, u32)], note: Option<BridgeNote>) -> DeviceState {
    DeviceState {
        device: DeviceId::from_bytes([8; 16]),
        name: "Phone".to_owned(),
        days: days
            .iter()
            .map(|(day, words)| (DayKey::new(*day), *words))
            .collect(),
        bridge: note,
        last_open: None,
        extra: wa_domain::Extra::new(),
    }
}

#[test]
fn week_sums_every_device() {
    let mut ws = fresh();
    let today = NOW.day(0).get();
    ws.apply_device(phone(
        &[(today - 3, 100), (today, 20), (today - 7, 999)],
        None,
    ));
    let scene = id_of(&ws, "Scene 1");
    write(&mut ws, &scene, "one two three");
    let week = ok(&mut ws, "stats.week", json!({"utc_offset_minutes": 0}));
    let expected = json!({"words_today": 23, "days_written": 2, "week": [100, 0, 0, 23, 0, 0, 0]});
    assert_eq!(
        week, expected,
        "Monday to today, both devices, last week left out"
    );
    let mine = &ws.store().devices[&me()];
    assert_eq!(
        mine.days.get(&NOW.day(0)),
        Some(&3),
        "only this device's file is written"
    );
    assert_eq!(mine.name, "Desktop", "under this device's name");
}

#[test]
fn words_count_on_the_writers_own_day() {
    let mut ws = fresh();
    let offset = 14 * 60;
    ok(&mut ws, "stats.week", json!({"utc_offset_minutes": offset}));
    ok(&mut ws, "stats.week", json!({"utc_offset_minutes": 0}));
    let scene = id_of(&ws, "Scene 1");
    write(&mut ws, &scene, "late night words");
    let days = &ws.store().devices[&me()].days;
    assert_eq!(
        days.keys().copied().collect::<Vec<_>>(),
        [NOW.day(offset)],
        "the local day, fixed by the first call of the session"
    );
    assert_ne!(
        NOW.day(offset),
        NOW.day(0),
        "which is already tomorrow in UTC terms"
    );
}

#[test]
fn word_total_follows_net_changes_and_the_trash() {
    let mut ws = fresh();
    let total = |w: &mut super::Ws| ok(w, "stats.words", Value::Null).as_u64().unwrap();
    let start = total(&mut ws);
    let scene = id_of(&ws, "Scene 1");
    write(&mut ws, &scene, "one two three four");
    assert_eq!(total(&mut ws), start + 4, "added words count");
    write(&mut ws, &scene, "one");
    assert_eq!(total(&mut ws), start + 1, "deleted words come off");
    ok(&mut ws, "page.trash", json!({"id": scene}));
    assert_eq!(total(&mut ws), start, "pages in the trash are left out");
    let days = &ws.store().devices[&me()].days;
    assert_eq!(days.get(&NOW.day(0)), Some(&4), "asking stores nothing");
}

#[test]
fn bridge_answers_the_newest_note_and_position() {
    let mut ws = fresh();
    assert_eq!(
        ok(&mut ws, "bridge.get", Value::Null),
        json!([null, null]),
        "nothing yet"
    );
    let older = BridgeNote {
        text: "Old".to_owned(),
        written: at(-DAY),
        page: None,
        extra: wa_domain::Extra::new(),
    };
    ws.apply_device(phone(&[], Some(older)));
    let scene = id_of(&ws, "Scene 1");
    ok(
        &mut ws,
        "bridge.set",
        json!({"text": "Start with the footprints", "page": scene}),
    );
    let open = json!({"page": scene, "cursor": 42});
    call_at(&mut ws, "bridge.last_open", open, at(5)).unwrap();
    let bridge = ok(&mut ws, "bridge.get", Value::Null);
    let note = json!({"text": "Start with the footprints", "written": NOW.millis(), "page": scene});
    let last = json!({"page": scene, "cursor": 42, "at": NOW.millis() + 5});
    assert_eq!(
        bridge,
        json!([note, last]),
        "this device's note is the newest"
    );
    call_at(
        &mut ws,
        "bridge.set",
        json!({"text": "", "page": null}),
        at(9),
    )
    .unwrap();
    let cleared = ok(&mut ws, "bridge.get", Value::Null);
    assert_eq!(
        cleared[0],
        Value::Null,
        "an empty note clears, hiding older ones"
    );
    let missing = json!({"page": PageId::from_bytes([5; 16]), "cursor": 0});
    assert_eq!(
        call(&mut ws, "bridge.last_open", missing),
        Err(ApiError::NotFound),
        "known pages only"
    );
}

#[test]
fn exports_build_markdown_and_the_manuscript() {
    let mut ws = fresh();
    let scene = id_of(&ws, "Scene 1");
    write(&mut ws, &scene, "It began. %%cut?%%");
    let export = ok(&mut ws, "export.markdown", Value::Null);
    let files: BTreeMap<String, String> =
        serde_json::from_value::<Vec<(String, String)>>(export["files"].clone())
            .unwrap()
            .into_iter()
            .collect();
    assert!(
        files.keys().any(|path| path.starts_with("Manuscript/")),
        "binder pages: {files:?}"
    );
    assert!(
        files.keys().any(|path| path.starts_with("Templates/")),
        "templates too"
    );
    let book = id_of(&ws, "My Book");
    let text = ok(&mut ws, "export.compile", json!({"root": book}));
    let text = text.as_str().unwrap();
    assert!(
        text.starts_with("# My Book"),
        "the book is the top heading: {text:?}"
    );
    assert!(
        text.contains("It began.") && !text.contains("cut?"),
        "comments are dropped"
    );
    let missing = json!({"root": PageId::from_bytes([6; 16])});
    assert_eq!(
        call(&mut ws, "export.compile", missing),
        Err(ApiError::NotFound),
        "known roots only"
    );
}
