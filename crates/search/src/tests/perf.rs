//! Ignored performance check, run with `--release -- --ignored`.

use std::time::Instant;

use wa_domain::{KindKey, PageId};

use crate::{Index, SearchDoc};

const VOCAB: usize = 8000;

fn skewed(seed: usize) -> usize {
    let (a, b, c) = (
        (seed >> 33) % VOCAB,
        (seed >> 17) % VOCAB,
        (seed >> 5) % VOCAB,
    );
    a * b / VOCAB * c / VOCAB
}

fn vocab() -> Vec<String> {
    (0..VOCAB)
        .map(|i| format!("w{}x{}", i * 7919 % 10007, i % 13))
        .collect()
}

fn body(words: &[String], seed: &mut usize) -> String {
    let mut out = String::new();
    for _ in 0..2000 {
        *seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        out.push_str(&words[skewed(*seed)]);
        out.push(' ');
    }
    out
}

fn make_doc(n: u32, kind: &KindKey, body: String) -> SearchDoc {
    let mut bytes = [0_u8; 16];
    bytes[12..].copy_from_slice(&n.to_be_bytes());
    SearchDoc {
        id: PageId::from_bytes(bytes),
        title: format!("Chapter {n} of the long story"),
        aliases: vec![],
        kind: kind.clone(),
        body,
    }
}

#[test]
#[ignore = "performance measurement"]
fn build_and_query_timings() {
    let words = vocab();
    let kind = KindKey::new("note").unwrap();
    let mut seed: usize = 12345;
    let docs: Vec<SearchDoc> = (0..1000)
        .map(|n| make_doc(n, &kind, body(&words, &mut seed)))
        .collect();
    let mut index = Index::new();
    let started = Instant::now();
    for doc in docs {
        index.upsert(doc);
    }
    let took = started.elapsed();
    let queried = Instant::now();
    let text = index.text(
        &format!("{} {}", words[3], words[1].get(..2).unwrap_or("w")),
        &[],
        20,
    );
    let query = queried.elapsed();
    let fuzzed = Instant::now();
    let titles = index.titles("chpt story", 20);
    let fuzzy = fuzzed.elapsed();
    std::println!(
        "build {took:?} text {query:?} ({}) titles {fuzzy:?} ({})",
        text.len(),
        titles.len()
    );
}
