//! `page.appearances` and `names.harvest` on a synthetic 150,000-word manuscript.
//!
//! The bound is loose so it holds in debug builds; for real numbers run
//! `cargo test -p wa-workspace --release --locked mentions_perf -- --nocapture`.

use core::fmt::Write as _;
use std::time::{Duration, Instant};

use serde_json::json;
use wa_domain::{KindKey, Page, PageId, Timestamp};

use super::me;
use crate::state::blank_meta;
use crate::{Loaded, MemoryStore, Workspace};

const SCENES: u32 = 375;
const LINE: &str = "The tide came in over the flats and the glass remembered every face. ";

fn id(n: u32) -> PageId {
    let mut bytes = [0_u8; 16];
    bytes[..4].copy_from_slice(&n.to_be_bytes());
    bytes[15] = 1;
    PageId::from_bytes(bytes)
}

fn page(n: u32, kind: &str, title: String, body: String, aliases: &[&str]) -> Page {
    let mut meta = blank_meta(
        KindKey::new(kind).unwrap(),
        title,
        Timestamp::from_millis(0),
    );
    meta.aliases = aliases.iter().map(|alias| (*alias).to_owned()).collect();
    Page {
        id: id(n),
        meta,
        body,
        extra: wa_domain::Extra::new(),
    }
}

/// About 400 words: 30 plain lines, mentions of Iris, a link to her, and other names.
fn scene_body(n: u32) -> String {
    let mut body = LINE.repeat(30);
    write!(
        body,
        "\nIris's lamp, then [[@{}|the girl]] and Odalys Pell. ",
        id(0)
    )
    .unwrap();
    writeln!(
        body,
        "Later Wick{} met Iris Vantongeren by the harbour.",
        n % 40
    )
    .unwrap();
    body
}

#[test]
fn a_long_manuscript_answers_quickly() {
    let mut pages = vec![page(
        0,
        "character",
        "Iris Vantongeren".to_owned(),
        String::new(),
        &["Iris"],
    )];
    pages.extend((1..=SCENES).map(|n| page(n, "scene", format!("Scene {n}"), scene_body(n), &[])));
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
    let found = super::ok(&mut ws, "page.appearances", json!({"id": id(0)}));
    let appearances = started.elapsed();
    assert_eq!(found.as_array().map(Vec::len), Some(375), "every scene");
    assert_eq!(found[0]["unlinked"], 2, "Iris's and Iris Vantongeren");
    let again = Instant::now();
    let names = super::ok(&mut ws, "names.harvest", json!({"min": 3}));
    let harvest = again.elapsed();
    assert_eq!(names[0]["name"], "Odalys Pell", "the most frequent name");
    assert_eq!(names[0]["count"], 375, "once per scene");
    println!("{words} words: page.appearances {appearances:?}, names.harvest {harvest:?}");
    assert!(
        appearances < Duration::from_secs(5),
        "appearances in {appearances:?}"
    );
    assert!(harvest < Duration::from_secs(5), "harvest in {harvest:?}");
}
