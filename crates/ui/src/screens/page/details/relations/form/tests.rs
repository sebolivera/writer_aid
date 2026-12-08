use wa_api::{RelationDraft, RelationRow};
use wa_domain::{PageId, RelationId};

use super::{Form, choices};

fn page(n: u8) -> PageId {
    PageId::from_bytes([n; 16])
}

/// "Iris (1) — mentor of — Maren (2)", as stored.
fn stored() -> RelationRow {
    RelationRow {
        id: RelationId::from_bytes([9; 16]),
        other: page(1),
        title: "Iris".to_owned(),
        kind: None,
        role: "mentor of".to_owned(),
        conflict: false,
        draft: RelationDraft {
            from: Some(page(1)),
            to: Some(page(2)),
            label: "mentor of".to_owned(),
            back: "student of".to_owned(),
            note: "N".to_owned(),
            start: Some(1200),
            end: None,
        },
    }
}

#[test]
fn a_new_relationship_goes_from_the_other_page_to_this_one() {
    let mut form = Form::new(page(2));
    assert_eq!(form.problem(), Some("Pick the other page."), "empty");
    form.other = Some(page(1));
    assert!(form.problem().is_some(), "no labels yet");
    form.choose("mentor of");
    assert_eq!(form.reverse, "student of", "the pair's other half");
    assert_eq!(form.problem(), None, "ready");
    let draft = form.draft();
    assert_eq!((draft.from, draft.to), (Some(page(1)), Some(page(2))));
    assert_eq!(
        (draft.label.as_str(), draft.back.as_str()),
        ("mentor of", "student of")
    );
    assert_eq!((draft.start, draft.end), (None, None), "no story days");
}

#[test]
fn an_edit_keeps_the_stored_direction_from_either_end() {
    let row = stored();
    let on_maren = Form::edit(page(2), &row);
    assert_eq!(
        (on_maren.role.as_str(), on_maren.reverse.as_str()),
        ("mentor of", "student of")
    );
    assert_eq!(on_maren.draft(), row.draft, "unchanged");
    let mut seen_from_iris = row.clone();
    seen_from_iris.other = page(2);
    let mut on_iris = Form::edit(page(1), &seen_from_iris);
    assert_eq!(on_iris.role, "student of", "Maren is Iris's student");
    assert_eq!(on_iris.draft(), row.draft, "unchanged from this end too");
    on_iris.other = Some(page(3));
    on_iris.choose("friend of");
    let changed = on_iris.draft();
    assert_eq!(
        (changed.from, changed.to),
        (Some(page(1)), Some(page(3))),
        "Iris stays first"
    );
    assert_eq!(changed.label, "friend of", "both halves");
    assert_eq!(
        changed.start,
        Some(1200),
        "story days kept for the calendar"
    );
}

#[test]
fn a_page_never_relates_to_itself_and_choices_are_unique() {
    let mut form = Form::new(page(2));
    form.other = Some(page(2));
    form.choose("friend of");
    assert_eq!(form.problem(), Some("A page cannot relate to itself."));
    let all = choices();
    assert!(
        all.contains(&"works for") && all.contains(&"sibling of"),
        "both halves"
    );
    let mut unique = all.clone();
    unique.dedup();
    assert_eq!(unique.len(), all.len(), "each once");
    form.choose("not a ready-made one");
    assert_eq!(form.role, "friend of", "free text is typed, not chosen");
}
