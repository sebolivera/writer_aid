//! Speed of `page.get` on a 1,000-page workspace.
//!
//! `cargo test -p wa-workspace --release --locked -- --ignored --nocapture`

use core::fmt::Write as _;
use std::time::{Duration, Instant};

use serde_json::json;
use wa_domain::{KindKey, Page, PageId, Timestamp};

use super::{Ws, me, ok};
use crate::state::blank_meta;
use crate::{Loaded, MemoryStore, Workspace};

const PAGES: u32 = 1_000;
const WORDS: &str = "the tide came in over the flats and the glass remembered every face ";

fn id(n: u32) -> PageId {
    let mut bytes = [0_u8; 16];
    bytes[..4].copy_from_slice(&n.to_be_bytes());
    PageId::from_bytes(bytes)
}

/// A scene of about 400 words linking to the hub and to two other scenes.
fn page(n: u32, kind: &KindKey) -> Page {
    let mut body = WORDS.repeat(30);
    for target in [id(0), id((n + 1) % PAGES), id((n + 7) % PAGES)] {
        writeln!(body, "She thought of [[@{target}|her]] again.").unwrap();
    }
    let meta = blank_meta(
        kind.clone(),
        format!("Scene {n}"),
        Timestamp::from_millis(0),
    );
    Page {
        id: id(n),
        meta,
        body,
        extra: wa_domain::Extra::new(),
    }
}

/// Answers `page.get` for `id`, how long it took, and how many backlinks it had.
fn timed_get(ws: &mut Ws, id: PageId) -> (Duration, Option<usize>) {
    let started = Instant::now();
    let view = ok(ws, "page.get", json!({"id": id}));
    (
        started.elapsed(),
        view["backlinks"].as_array().map(Vec::len),
    )
}

#[test]
#[ignore = "timing; run in release with --ignored"]
fn page_get_is_fast_on_a_thousand_pages() {
    let kind = KindKey::new("scene").unwrap();
    let pages = (0..PAGES).map(|n| page(n, &kind)).collect();
    let loaded = Loaded {
        pages,
        ..Loaded::default()
    };
    let mut ws = Workspace::open(loaded, me(), "Desk".to_owned(), MemoryStore::default());
    let (ordinary, links) = timed_get(&mut ws, id(500));
    assert_eq!(links, Some(2), "two scenes link here");
    let (hub, hub_links) = timed_get(&mut ws, id(0));
    assert_eq!(hub_links, Some(999), "every scene links here");
    println!("page.get on {PAGES} pages: ordinary {ordinary:?}, hub with 999 backlinks {hub:?}");
    assert!(ordinary < Duration::from_millis(5), "page.get under 5 ms");
    assert!(hub < Duration::from_millis(50), "even with 999 backlinks");
}
