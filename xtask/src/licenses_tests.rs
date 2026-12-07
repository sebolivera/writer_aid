//! Tests for the pure part of `cargo xtask licenses`.

use crate::licenses_text::{APACHE_2, Component, Group, fallback, group, render, tidy};

fn component(label: &str, texts: &[&str]) -> Component {
    Component {
        label: label.to_owned(),
        texts: texts.iter().map(|&text| text.to_owned()).collect(),
    }
}

#[test]
fn identical_texts_are_kept_once() {
    let groups = group(&[
        component("b 2.0", &["MIT text\r\n"]),
        component("a 1.0", &["MIT text", "Apache text"]),
        component("c 0.1", &["  MIT   text  "]),
    ]);
    assert_eq!(
        groups,
        [
            Group {
                used_by: vec!["a 1.0".to_owned()],
                text: "Apache text".to_owned(),
            },
            Group {
                used_by: vec!["a 1.0".to_owned(), "b 2.0".to_owned(), "c 0.1".to_owned()],
                text: "MIT text".to_owned(),
            },
        ],
        "spacing is ignored; the first component's copy is shown; sorted"
    );
}

#[test]
fn the_order_of_components_does_not_matter() {
    let one = [component("x 1", &["T"]), component("y 1", &["U"])];
    let two = [component("y 1", &["U"]), component("x 1", &["T"])];
    assert_eq!(
        render(2, &[], &group(&one)),
        render(2, &[], &group(&two)),
        "stable"
    );
}

#[test]
fn a_choice_takes_the_preferred_license() {
    let texts = fallback("Zlib OR Apache-2.0 OR MIT", "Ann <ann@example.org>").unwrap();
    assert_eq!(texts.len(), 1, "one license of the choice");
    assert!(
        texts[0].starts_with("Copyright (c) Ann <ann@example.org>\n"),
        "MIT, filled in"
    );
    assert_eq!(
        fallback("Apache-2.0/MIT", "x").unwrap().len(),
        1,
        "old slash form"
    );
    assert_eq!(fallback("Apache-2.0", "x").unwrap()[0], APACHE_2, "Apache");
}

#[test]
fn every_license_of_a_conjunction_is_included() {
    let texts = fallback("(MIT OR Apache-2.0) AND BSD-3-Clause", "x").unwrap();
    assert_eq!(texts.len(), 3, "all named licenses, to be safe");
    let mpl = fallback("MPL-2.0", "x").unwrap();
    assert!(
        mpl[0].contains("https://mozilla.org/MPL/2.0/"),
        "MPL notice"
    );
    assert!(
        fallback("Apache-2.0 WITH LLVM-exception", "x").is_ok(),
        "exception skipped"
    );
}

#[test]
fn an_unknown_license_fails() {
    assert!(fallback("GPL-3.0-only", "x").is_err(), "no text to show");
    assert!(fallback("", "x").is_err(), "no license at all");
}

#[test]
fn the_file_lists_sources_and_texts() {
    let groups = group(&[component("a 1", &["T"])]);
    let out = render(
        1,
        &["a 1: https://crates.io/crates/a/1".to_owned()],
        &groups,
    );
    assert!(out.contains("1 open-source components"), "{out}");
    assert!(
        out.contains("  a 1: https://crates.io/crates/a/1\n"),
        "{out}"
    );
    assert!(out.contains("Used by: a 1\n"), "{out}");
    assert_eq!(tidy("\n\nx  \r\ny\n\n"), "x\ny", "tidy");
}
