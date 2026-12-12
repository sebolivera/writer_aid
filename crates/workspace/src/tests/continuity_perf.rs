//! `continuity.list` on a synthetic 150,000-word manuscript where every scene is dated after
//! the death of 40 characters: the worst case for the life check.
//!
//! The bound is loose so it holds in debug builds; for real numbers run
//! `cargo test -p wa-workspace --release --locked continuity_perf -- --nocapture`.

use core::fmt::Write as _;
use std::time::{Duration, Instant};

use serde_json::json;
use wa_domain::{KindKey, Page, PageId, Rank, StoryDate, StoryMoment, Timestamp};

use super::me;
use crate::state::blank_meta;
use crate::{Loaded, MemoryStore, Workspace};

const SCENES: u32 = 375;
const PEOPLE: u32 = 40;
const LINE: &str = "The tide came in over the flats and the glass remembered every face. ";

fn id(n: u32) -> PageId {
    let mut bytes = [0_u8; 16];
    bytes[..4].copy_from_slice(&n.to_be_bytes());
    bytes[15] = 2;
    PageId::from_bytes(bytes)
}

fn page(n: u32, kind: &str, title: String, body: String, date: StoryDate) -> Page {
    let mut meta = blank_meta(
        KindKey::new(kind).unwrap(),
        title,
        Timestamp::from_millis(0),
    );
    meta.story_date = Some(date);
    meta.rank = Rank::initial();
    Page {
        id: id(n),
        meta,
        body,
        extra: wa_domain::Extra::new(),
    }
}

/// About 400 words: plain lines, two of the dead named, and a link to no page.
fn scene_body(n: u32) -> String {
    let mut body = LINE.repeat(31);
    write!(
        body,
        "\nWarden{} spoke of Warden{}. ",
        n % PEOPLE,
        (n + 7) % PEOPLE
    )
    .unwrap();
    writeln!(body, "See [[Lost note {n}]] and [[@{}]].", id(SCENES + 1)).unwrap();
    body
}

#[test]
fn a_long_manuscript_is_linted_quickly() {
    let mut pages: Vec<Page> = (1..=SCENES)
        .map(|n| {
            let date = StoryDate::on(1_000 + i64::from(n));
            page(n, "scene", format!("Scene {n}"), scene_body(n), date)
        })
        .collect();
    for person in 0..PEOPLE {
        let mut life = StoryDate::on(0);
        life.end = Some(StoryMoment::on(500));
        let title = format!("Warden{person}");
        pages.push(page(
            SCENES + 2 + person,
            "character",
            title,
            String::new(),
            life,
        ));
    }
    let words: u32 = pages
        .iter()
        .map(|page| wa_domain::count_words(&page.body))
        .sum();
    assert!(words > 150_000, "{words} words");
    let loaded = Loaded {
        pages,
        ..Loaded::default()
    };
    let mut ws = Workspace::open(loaded, me(), "Desk".to_owned(), MemoryStore::default());
    let started = Instant::now();
    let found = super::ok(&mut ws, "continuity.list", json!(null));
    let took = started.elapsed();
    let count = |kind: &str| {
        let all = found.as_array().unwrap();
        all.iter().filter(|it| it["kind"] == kind).count()
    };
    assert_eq!(count("after_death"), 750, "two per scene");
    assert_eq!(count("dangling_link"), 750, "two per scene");
    println!("{words} words: continuity.list {took:?}");
    assert!(took < Duration::from_secs(5), "continuity.list in {took:?}");
}
