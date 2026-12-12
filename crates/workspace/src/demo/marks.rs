//! A few synthetic reading marks for the demo: open ones of each kind, a done one, and one
//! whose passage was rewritten, so it is detached.

use wa_api::ApiError;
use wa_domain::{Anchor, Extra, Mark, MarkKind, MarkRecord, Page, Timestamp};

use super::{demo_page_id, stable_id};
use crate::ctx::Ctx;

/// Page key, quoted passage, kind, note, done.
const MARKS: [(&str, &str, MarkKind, &str, bool); 6] = [
    (
        "s_arrival",
        "arguing with a carter about the price of crossing it",
        MarkKind::Fix,
        "Too long. Split the sentence?",
        false,
    ),
    (
        "s_lamp",
        "as though it might bite",
        MarkKind::Good,
        "",
        false,
    ),
    ("s_pane", "Dull.", MarkKind::Cut, "", false),
    (
        "s_harbor",
        "smoked fish",
        MarkKind::Check,
        "Sold in paper twists at the time?",
        false,
    ),
    (
        "s_ledger",
        "cold tea and lavender",
        MarkKind::Idea,
        "Bring the smell back in chapter 5.",
        false,
    ),
    (
        "s_arrival",
        "Gullmere",
        MarkKind::Check,
        "Spelling, as on the map.",
        true,
    ),
];

/// Writes the demo marks on `pages` through the store.
pub(super) fn write(cx: &mut Ctx<'_>, pages: &[Page]) -> Result<(), ApiError> {
    for (number, (key, quote, kind, note, done)) in (0_u8..).zip(MARKS) {
        let page = demo_page_id(key);
        let Some(body) = pages.iter().find(|it| it.id == page).map(|it| &it.body) else {
            continue;
        };
        let Some(start) = body.find(quote) else {
            continue;
        };
        let Some(anchor) = Anchor::around(body, start..start + quote.len()) else {
            continue;
        };
        put(cx, (number, page), anchor, (kind, note, done))?;
    }
    let detached = Anchor {
        quote: "The table was laid for six.".to_owned(),
        prefix: String::new(),
        suffix: String::new(),
        offset: 0,
        extra: Extra::new(),
    };
    let note = ("Rewritten since: still true?", false);
    put(
        cx,
        (9, demo_page_id("s_supper")),
        detached,
        (MarkKind::Fix, note.0, note.1),
    )
}

fn put(
    cx: &mut Ctx<'_>,
    (number, page): (u8, wa_domain::PageId),
    anchor: Anchor,
    (kind, note, done): (MarkKind, &str, bool),
) -> Result<(), ApiError> {
    let made = Timestamp::from_millis(
        cx.now
            .millis()
            .saturating_sub(i64::from(number) * 3_600_000),
    );
    let mark = Mark {
        id: stable_id(&format!("mark:{number}")),
        page,
        kind,
        note: note.to_owned(),
        anchor,
        created: made,
        updated: made,
        done: done.then_some(cx.now),
        conflict: false,
        extra: Extra::new(),
    };
    cx.put_mark(MarkRecord::Live(Box::new(mark)))
}
