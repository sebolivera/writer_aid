//! The desk's small cards: the inbox (count, the two newest captures, "Sort them") and the
//! loose ends (TKs and comments, "Review").

use leptos::either::Either;
use leptos::prelude::{
    AriaAttributes, ClassAttribute, CollectView, ElementChild, Get, IntoView, RwSignal, component,
    view,
};
use wa_api::{LooseEndRow, PageSummary};

use super::super::search::kit::count;
use crate::components::Icon;

/// How many captures the card shows.
const SHOWN: usize = 2;

/// The inbox card.
#[component]
pub fn InboxCard(
    /// Captures waiting, newest first.
    captures: RwSignal<Option<Vec<PageSummary>>>,
) -> impl IntoView {
    move || {
        captures.get().map(|list| {
            let body = if list.is_empty() {
                Either::Left(view! {
                    <p class="wa-desk__card-text">"Nothing waiting. Capture a stray line from anywhere."</p>
                })
            } else {
                let newest = list
                    .iter()
                    .take(SHOWN)
                    .map(|capture| view! { <li class="wa-desk__capture">{capture.title.clone()}</li> })
                    .collect_view();
                Either::Right(view! { <ul class="wa-desk__captures">{newest}</ul> })
            };
            let action = if list.is_empty() {
                view! { <a class="wa-btn wa-btn--text" href="/capture">"Capture"</a> }
            } else {
                view! { <a class="wa-btn wa-btn--text" href="/inbox">"Sort them"</a> }
            };
            view! {
                <section class="wa-card wa-desk__card" aria-label="Inbox">
                    <h3 class="wa-desk__card-title"><Icon name="inbox" />"Inbox"</h3>
                    <p class="wa-desk__figure">{count(list.len(), "capture", "captures")}</p>
                    {body}
                    <div class="wa-desk__card-actions">{action}</div>
                </section>
            }
        })
    }
}

/// "5 TKs and 6 comments" (or just one of them).
pub fn loose_line(rows: &[LooseEndRow]) -> String {
    let tks = rows.iter().filter(|row| row.is_tk).count();
    let comments = rows.len() - tks;
    match (tks, comments) {
        (0, 0) => "No TKs or comments. A clean slate.".to_owned(),
        (_, 0) => count(tks, "TK", "TKs"),
        (0, _) => count(comments, "comment", "comments"),
        _ => format!(
            "{} and {}",
            count(tks, "TK", "TKs"),
            count(comments, "comment", "comments")
        ),
    }
}

/// The loose ends card.
#[component]
pub fn LooseCard(
    /// Every TK and comment.
    rows: RwSignal<Option<Vec<LooseEndRow>>>,
) -> impl IntoView {
    move || {
        rows.get().map(|list| {
            let mut pages: Vec<_> = list.iter().map(|row| row.page).collect();
            pages.sort_unstable();
            pages.dedup();
            let spread = (!list.is_empty()).then(|| {
                view! { <p class="wa-desk__card-text">{format!("Across {}.", count(pages.len(), "page", "pages"))}</p> }
            });
            view! {
                <section class="wa-card wa-desk__card" aria-label="Loose ends">
                    <h3 class="wa-desk__card-title"><Icon name="edit" />"Loose ends"</h3>
                    <p class="wa-desk__figure">{loose_line(&list)}</p>
                    {spread}
                    <div class="wa-desk__card-actions">
                        <a class="wa-btn wa-btn--text" href="/search?tab=loose">"Review"</a>
                    </div>
                </section>
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use wa_api::LooseEndRow;
    use wa_domain::PageId;

    use super::loose_line;

    fn row(is_tk: bool) -> LooseEndRow {
        LooseEndRow {
            page: PageId::from_bytes([1; 16]),
            title: "Night".to_owned(),
            is_tk,
            text: "TK".to_owned(),
            offset: 0,
        }
    }

    #[test]
    fn loose_ends_are_counted_by_kind() {
        assert_eq!(
            loose_line(&[]),
            "No TKs or comments. A clean slate.",
            "none"
        );
        assert_eq!(loose_line(&[row(true)]), "1 TK", "one tk");
        assert_eq!(
            loose_line(&[row(false), row(false)]),
            "2 comments",
            "comments"
        );
        assert_eq!(
            loose_line(&[row(true), row(false)]),
            "1 TK and 1 comment",
            "both"
        );
    }
}
