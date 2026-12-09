use std::collections::BTreeSet;

use wa_api::NameCandidate;

use super::{counts, shown};

fn name(text: &str) -> NameCandidate {
    NameCandidate {
        name: text.to_owned(),
        count: 3,
        scenes: 2,
        examples: Vec::new(),
    }
}

#[test]
fn ignored_names_are_left_out_in_order() {
    let found = [name("Odalys Pell"), name("Wick"), name("Bellwater")];
    let ignored: BTreeSet<String> = ["Wick".to_owned()].into();
    let names: Vec<String> = shown(&found, &ignored)
        .into_iter()
        .map(|n| n.name)
        .collect();
    assert_eq!(names, ["Odalys Pell", "Bellwater"], "Wick set aside");
}

#[test]
fn counts_read_as_words() {
    assert_eq!(counts(12, 4), "12 times in 4 scenes", "plural");
    assert_eq!(counts(1, 1), "once in 1 scene", "single");
}
