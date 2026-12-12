use wa_api::MarkRow;
use wa_domain::{MarkId, MarkKind, PageId, Timestamp};

use super::{Filter, chapters, where_it_is};

fn row(kind: MarkKind, chapter: u8, done: bool) -> MarkRow {
    MarkRow {
        id: MarkId::from_bytes([chapter; 16]),
        kind,
        note: String::new(),
        quote: "q".to_owned(),
        page: PageId::from_bytes([9; 16]),
        page_title: "Scene".to_owned(),
        chapter: Some(PageId::from_bytes([chapter; 16])),
        chapter_title: format!("Chapter {chapter}"),
        at: Some(0),
        done: done.then(|| Timestamp::from_millis(1)),
        created: Timestamp::from_millis(0),
        conflict: false,
        page_gone: false,
    }
}

#[test]
fn filters_combine() {
    let rows = [
        row(MarkKind::Fix, 1, false),
        row(MarkKind::Cut, 2, false),
        row(MarkKind::Fix, 2, true),
    ];
    let shown = |filter: Filter| rows.iter().filter(|r| filter.keeps(r)).count();
    assert_eq!(shown(Filter::default()), 2, "open ones");
    let fixes = Filter {
        kind: Some(MarkKind::Fix),
        ..Filter::default()
    };
    assert_eq!(shown(fixes), 1, "by kind");
    let second = Filter {
        chapter: Some(PageId::from_bytes([2; 16])),
        ..Filter::default()
    };
    assert_eq!(shown(second), 1, "by chapter");
    let done = Filter {
        done: true,
        ..Filter::default()
    };
    assert_eq!(shown(done), 1, "done ones");
    let names: Vec<String> = chapters(&rows)
        .into_iter()
        .map(|(_, title)| title)
        .collect();
    assert_eq!(names, ["Chapter 1", "Chapter 2"], "once each, in order");
}

#[test]
fn a_row_says_where_it_is_and_what_is_wrong() {
    let mut fine = row(MarkKind::Fix, 1, false);
    assert_eq!(where_it_is(&fine), ("Chapter 1 · Scene".to_owned(), None));
    fine.at = None;
    assert_eq!(
        where_it_is(&fine).1,
        Some(" · Text changed: passage not found")
    );
    fine.page_gone = true;
    assert_eq!(
        where_it_is(&fine),
        ("Page deleted".to_owned(), Some(" · Its page was deleted"))
    );
    fine.conflict = true;
    assert_eq!(where_it_is(&fine).1, Some(" · Kept from a sync conflict"));
}
