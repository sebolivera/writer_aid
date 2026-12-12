//! `calendar.get/set`, `timeline.list`, `timeline.lens` and story dates in `page.save_details`.

use serde_json::{Value, json};
use wa_domain::builtin;

use super::{call, create, fresh, id_of, ok, pid, reopened, seen, titles, write};
use crate::tests::Ws;

fn tide() -> Value {
    json!({"months": [{"name": "Thaw", "days": 30}, {"name": "Ember", "days": 10}],
        "weekdays": ["Moonday", "Tideday"], "first_year": 300, "year_format": "Year # of the Tide"})
}

/// Sets the story date of page `id` as a writer who has seen the page.
fn date(ws: &mut Ws, id: &Value, story_date: &Value) {
    let page = &ws.state.pages[&serde_json::from_value(id.clone()).unwrap()];
    let mut meta = json!(wa_api::EditableMeta::of(&page.meta));
    meta["story_date"] = story_date.clone();
    let args = seen(ws, json!({"id": id, "meta": meta}));
    ok(ws, "page.save_details", args);
}

fn on(day: i64) -> Value {
    json!({"start": {"day": day}})
}

#[test]
fn the_calendar_is_a_hidden_page_made_on_first_save() {
    let mut ws = fresh();
    let empty = ok(&mut ws, "calendar.get", json!(null));
    assert_eq!(empty["page"], Value::Null, "no page until it is saved");
    assert_eq!(empty["calendar"]["months"], json!([]), "plain days");
    let saved = ok(&mut ws, "calendar.set", json!({"calendar": tide()}));
    assert_eq!(saved["calendar"]["months"][1]["name"], "Ember");
    assert_eq!(saved["others"], json!([]));
    let mut again = reopened(&ws);
    let after = ok(&mut again, "calendar.get", json!(null));
    assert_eq!(after, saved, "stored");
    let wiki = ok(&mut again, "wiki.list", json!(null));
    let calendar = json!(builtin::CALENDAR);
    let groups = wiki.as_array().unwrap();
    assert!(
        groups.iter().all(|group| group["kind"] != calendar),
        "not a wiki kind"
    );
}

#[test]
fn a_calendar_saved_over_one_not_seen_keeps_that_one_as_a_copy() {
    let mut ws = fresh();
    ok(&mut ws, "calendar.set", json!({"calendar": tide()}));
    let mut mine = tide();
    mine["first_year"] = json!(1);
    let writes = ws.store().writes;
    let seen_it = ok(
        &mut ws,
        "calendar.set",
        json!({"calendar": mine, "base": tide()}),
    );
    assert_eq!(ws.store().writes, writes + 1, "one write, no copy");
    assert_eq!(seen_it["others"], json!([]));
    let mut theirs = tide();
    theirs["weekdays"] = json!([]);
    let stale = json!({"calendar": theirs, "base": tide()});
    let view = ok(&mut ws, "calendar.set", stale);
    assert_eq!(view["calendar"]["weekdays"], json!([]), "the save wins");
    assert_eq!(
        view["others"][0]["calendar"]["first_year"], 1,
        "the unseen one is kept"
    );
    let broken = json!({"calendar": {"months": [{"name": "Void", "days": 0}]}});
    assert!(call(&mut ws, "calendar.set", broken).is_err(), "refused");
}

#[test]
fn the_timeline_orders_by_story_time_then_binder_order() {
    let mut ws = fresh();
    ok(&mut ws, "calendar.set", json!({"calendar": tide()}));
    let chapter = id_of(&ws, "Chapter 1");
    let first = id_of(&ws, "Scene 1");
    let second = create(&mut ws, "scene", "Scene 2", &chapter);
    let third = create(&mut ws, "scene", "Scene 3", &chapter);
    create(&mut ws, "scene", "Scene 4", &chapter);
    date(
        &mut ws,
        &first,
        &json!({"start": {"day": 31, "time": "dusk"}}),
    );
    date(&mut ws, &second, &on(31));
    date(
        &mut ws,
        &third,
        &json!({"start": {"day": 2}, "end": {"day": 4}}),
    );
    let line = ok(&mut ws, "timeline.list", json!(null));
    let dated = &line["dated"];
    assert_eq!(titles(dated, "page"), ["Scene 3", "Scene 2", "Scene 1"]);
    assert_eq!(
        dated[0]["when"],
        "Moonday 3 Thaw, Year 300 of the Tide – Moonday 5 Thaw, Year 300 of the Tide"
    );
    let gaps: Vec<&Value> = dated
        .as_array()
        .unwrap()
        .iter()
        .map(|e| &e["gap"])
        .collect();
    assert_eq!(
        gaps,
        [&Value::Null, &json!(29), &json!(0)],
        "same day: no gap"
    );
    assert_eq!(titles(&line["undated"], ""), ["Scene 4"]);
}

#[test]
fn the_lens_shows_neighbours_and_ages_of_linked_characters() {
    let mut ws = fresh();
    ok(&mut ws, "calendar.set", json!({"calendar": tide()}));
    let chapter = id_of(&ws, "Chapter 1");
    let scene = id_of(&ws, "Scene 1");
    let later = create(&mut ws, "scene", "Later", &chapter);
    let mara = create(&mut ws, "character", "Mara", &Value::Null);
    let old = create(&mut ws, "character", "Old Bram", &Value::Null);
    create(&mut ws, "character", "Undated", &Value::Null);
    date(&mut ws, &mara, &on(-400));
    date(
        &mut ws,
        &old,
        &json!({"start": {"day": -900}, "end": {"day": 5}}),
    );
    date(&mut ws, &scene, &on(10));
    date(&mut ws, &later, &on(13));
    write(
        &mut ws,
        &scene,
        "[[Mara]] and [[Old Bram]] meet [[Undated]].",
    );
    let lens = ok(&mut ws, "timeline.lens", json!({"id": scene}));
    assert_eq!(lens["previous"], Value::Null);
    assert_eq!(lens["next"]["page"]["title"], "Later");
    assert_eq!(lens["next"]["days"], 3);
    let ages: Vec<(&Value, &Value)> = lens["ages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|age| (&age["page"]["title"], &age["age"]))
        .collect();
    assert_eq!(
        ages,
        [
            (&json!("Mara"), &json!("10 years")),
            (&json!("Old Bram"), &json!("no longer alive"))
        ]
    );
    let off = ok(&mut ws, "timeline.lens", json!({"id": mara}));
    assert_eq!(off["ages"], json!([]), "a character is not on the timeline");
    assert_eq!(off["when"], "Moonday 1 Thaw, Year 290 of the Tide");
    let undated = id_of(&ws, "Undated");
    let plain = ok(&mut ws, "timeline.lens", json!({"id": undated}));
    assert_eq!(
        plain,
        json!({"when": null, "previous": null, "next": null, "ages": []})
    );
}

#[test]
fn a_story_date_is_a_detail_like_the_others() {
    let mut ws = fresh();
    let scene = id_of(&ws, "Scene 1");
    date(
        &mut ws,
        &scene,
        &json!({"start": {"day": 4, "time": "dawn"}}),
    );
    let mut again = reopened(&ws);
    let page = &again.state.pages[&pid(&again, "Scene 1")];
    assert_eq!(page.meta.story_date.as_ref().unwrap().start.time, "dawn");
    let got = ok(&mut again, "page.get", json!({"id": scene}));
    assert_eq!(got["page"]["meta"]["story_date"]["start"]["day"], 4);
    let lens = ok(&mut again, "timeline.lens", json!({"id": scene}));
    assert_eq!(
        lens["when"], "Day 5 · dawn",
        "plain days without a calendar"
    );
}
