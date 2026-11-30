use wa_api::{MovePage, PageSummary, TreeNode};
use wa_domain::{KindKey, PageId, Timestamp};

use super::{Outline, Step, outline, place, step};

fn id(n: u8) -> PageId {
    PageId::from_bytes([n; 16])
}

fn node(n: u8, kind: &str, words: u32, children: Vec<TreeNode>) -> TreeNode {
    TreeNode {
        page: PageSummary {
            id: id(n),
            title: format!("Page {n}"),
            kind: KindKey::new(kind).unwrap(),
            status: None,
            synopsis: String::new(),
            words,
            updated: Timestamp::from_millis(0),
        },
        children,
    }
}

/// Book 1 › (chapter 2 › scenes 3, 4, 5), (chapter 6 › scene 7).
fn book() -> Vec<TreeNode> {
    let first = node(
        2,
        "chapter",
        0,
        vec![
            node(3, "scene", 100, vec![]),
            node(4, "scene", 20, vec![]),
            node(5, "scene", 3, vec![]),
        ],
    );
    let second = node(6, "chapter", 0, vec![node(7, "scene", 7, vec![])]);
    vec![node(1, "book", 1, vec![first, second])]
}

fn row_of(outline: &Outline, n: u8) -> &super::Row {
    outline
        .rows
        .iter()
        .find(|row| row.page.id == id(n))
        .unwrap()
}

#[test]
fn one_book_moves_to_the_header() {
    let found = outline(&book());
    assert_eq!(
        found.book.as_ref().map(|book| book.id),
        Some(id(1)),
        "book in the header"
    );
    let order: Vec<_> = found
        .rows
        .iter()
        .map(|row| (row.page.id, row.depth))
        .collect();
    let expected = [
        (id(2), 0),
        (id(3), 1),
        (id(4), 1),
        (id(5), 1),
        (id(6), 0),
        (id(7), 1),
    ];
    assert_eq!(order, expected, "reading order and depth");
    assert_eq!(row_of(&found, 2).total, 123, "chapter total");
    assert_eq!(
        row_of(&found, 4).ancestors,
        [id(2)],
        "ancestors in the list"
    );
}

#[test]
fn steps_follow_the_siblings() {
    let found = outline(&book());
    let middle = row_of(&found, 4);
    let moved = |s| step(middle, s);
    let to = |parent: u8, before: Option<u8>| {
        Some(MovePage {
            id: id(4),
            parent: Some(id(parent)),
            before: before.map(id),
        })
    };
    assert_eq!(moved(Step::Up), to(2, Some(3)), "before the one above");
    assert_eq!(moved(Step::Down), to(2, None), "after the last one");
    assert_eq!(moved(Step::Indent), to(3, None), "into the one above");
    assert_eq!(moved(Step::Outdent), to(1, Some(6)), "after its chapter");
    assert_eq!(
        step(row_of(&found, 3), Step::Up),
        None,
        "first has nothing above"
    );
    assert_eq!(
        step(row_of(&found, 2), Step::Outdent),
        None,
        "top rows stay in the book"
    );
}

#[test]
fn new_pages_land_near_the_open_one() {
    let found = outline(&book());
    let scene = KindKey::new("scene").unwrap();
    let chapter = KindKey::new("chapter").unwrap();
    let after_open = place(&found, Some(id(4)), &scene);
    assert_eq!(
        (after_open.parent, after_open.after),
        (Some(id(2)), Some(id(4))),
        "after the scene"
    );
    let in_chapter = place(&found, Some(id(6)), &scene);
    assert_eq!(
        (in_chapter.parent, in_chapter.after),
        (Some(id(6)), None),
        "end of the chapter"
    );
    let nothing_open = place(&found, None, &scene);
    assert_eq!(nothing_open.parent, Some(id(6)), "last chapter");
    let new_chapter = place(&found, Some(id(3)), &chapter);
    assert_eq!(
        (new_chapter.parent, new_chapter.after),
        (Some(id(1)), Some(id(2))),
        "after its chapter"
    );
    let first_chapter = place(&found, None, &chapter);
    assert_eq!(
        (first_chapter.parent, first_chapter.after),
        (Some(id(1)), None),
        "no parts: the book"
    );
}
