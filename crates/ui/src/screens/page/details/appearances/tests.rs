use wa_api::{Appearance, PageSummary};
use wa_domain::{KindKey, PageId, Timestamp, builtin};

use super::super::mentions::{heading, hint};
use super::{scenes_heading, tally};

fn found(linked: u32, unlinked: u32) -> Appearance {
    Appearance {
        scene: PageSummary {
            id: PageId::from_bytes([1; 16]),
            title: "Scene".to_owned(),
            kind: KindKey::new(builtin::SCENE).unwrap(),
            status: None,
            synopsis: String::new(),
            words: 0,
            updated: Timestamp::from_millis(0),
        },
        linked,
        unlinked,
        spots: Vec::new(),
    }
}

#[test]
fn headings_count_scenes_and_unlinked_mentions() {
    assert_eq!(scenes_heading(&[]), "Appears in no scene yet", "none");
    assert_eq!(
        scenes_heading(&[found(1, 0)]),
        "Appears in 1 scene",
        "all linked"
    );
    assert_eq!(
        scenes_heading(&[found(1, 2), found(0, 1)]),
        "Appears in 2 scenes · 3 unlinked",
        "some plain"
    );
    assert_eq!(tally(&found(1, 0)), "1 mention", "one");
    assert_eq!(tally(&found(3, 2)), "5 mentions · 2 unlinked", "several");
}

#[test]
fn the_section_says_mentioned_nowhere_until_something_names_the_page() {
    assert_eq!(heading(&[], 0), "Mentioned nowhere yet", "nothing");
    assert_eq!(heading(&[], 2), "Mentioned in 2 pages", "links only");
    assert_eq!(
        heading(&[found(0, 1)], 3),
        "Appears in 1 scene · 1 unlinked",
        "scenes first"
    );
    assert!(
        hint(true).contains("Also called"),
        "wiki pages explain names"
    );
    assert!(!hint(false).contains("Also called"), "others do not");
}
