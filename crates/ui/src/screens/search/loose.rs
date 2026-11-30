//! The Loose ends tab: every TK and comment grouped by page, narrowed by kind and by the
//! words typed; a row opens its page with the cursor on it (`?at=`).

use leptos::either::{Either, EitherOf3};
use leptos::prelude::{
    AddAnyAttr, AriaAttributes, ClassAttribute, CollectView, ElementChild, Get, GlobalAttributes,
    IntoView, RwSignal, Set, Signal, With, component, view,
};
use leptos::task::spawn_local;
use wa_api::{LooseEndRow, LooseEnds};
use wa_domain::PageId;

use super::kit::{count, page_at, page_href};
use crate::components::{Chip, ChipStyle, EmptyState, Icon};
use crate::state::use_app;

/// Which loose ends show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Only {
    /// TKs and comments.
    All,
    /// Only TKs.
    Tks,
    /// Only comments.
    Comments,
}

/// The loose ends of one page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageEnds {
    /// The page.
    pub page: PageId,
    /// Its title.
    pub title: String,
    /// Its TKs and comments, in text order.
    pub rows: Vec<LooseEndRow>,
}

/// Groups rows by page; pages keep the order in which they first appear.
pub fn by_page(rows: Vec<LooseEndRow>) -> Vec<PageEnds> {
    let mut groups: Vec<PageEnds> = Vec::new();
    for row in rows {
        match groups.iter_mut().find(|group| group.page == row.page) {
            Some(group) => group.rows.push(row),
            None => groups.push(PageEnds {
                page: row.page,
                title: row.title.clone(),
                rows: vec![row],
            }),
        }
    }
    groups
}

/// Whether a row passes the filter and contains the typed words (in its text or title).
pub fn keeps(row: &LooseEndRow, only: Only, words: &str) -> bool {
    let kind = match only {
        Only::All => true,
        Only::Tks => row.is_tk,
        Only::Comments => !row.is_tk,
    };
    let needle = words.trim().to_lowercase();
    kind && (needle.is_empty()
        || row.text.to_lowercase().contains(&needle)
        || row.title.to_lowercase().contains(&needle))
}

/// The Loose ends tab, narrowed by `query`.
#[component]
pub fn LooseTab(
    /// What the writer typed.
    query: RwSignal<String>,
) -> impl IntoView {
    let app = use_app();
    let rows = RwSignal::new(None::<Vec<LooseEndRow>>);
    let only = RwSignal::new(Only::All);
    spawn_local(async move {
        match app.call(&LooseEnds).await {
            Ok(found) => rows.set(Some(found)),
            Err(error) => app.toasts.error(&error),
        }
    });
    let chip = move |pick: Only, label: &'static str| filter_chip(rows, only, pick, label);
    let shown = move || {
        let (words, pick) = (query.get(), only.get());
        rows.get().map(|list| {
            let kept = list
                .into_iter()
                .filter(|row| keeps(row, pick, &words))
                .collect();
            by_page(kept)
        })
    };
    view! {
        <div class="wa-chip-set wa-find__chips" role="group" aria-label="Show">
            {chip(Only::All, "All")}
            {chip(Only::Tks, "TKs")}
            {chip(Only::Comments, "Comments")}
        </div>
        {move || match shown() {
            None => EitherOf3::A(view! { <p class="wa-find__count">"Gathering loose ends…"</p> }),
            Some(groups) if groups.is_empty() => EitherOf3::B(view! {
                <EmptyState icon="check" title="No loose ends" body="No TKs or comments here. Mark one with TK, or %%a note to yourself%%." />
            }),
            Some(groups) => EitherOf3::C(view! {
                <p class="wa-find__count">{summary(&groups)}</p>
                <div class="wa-loose">{groups.into_iter().map(group_view).collect_view()}</div>
            }),
        }}
    }
}

/// One filter chip with its count.
fn filter_chip(
    rows: RwSignal<Option<Vec<LooseEndRow>>>,
    only: RwSignal<Only>,
    pick: Only,
    label: &'static str,
) -> impl IntoView {
    let tally = move || {
        rows.with(|list| {
            list.as_ref().map_or(0, |list| {
                list.iter().filter(|row| keeps(row, pick, "")).count()
            })
        })
    };
    view! {
        <Chip
            variant=ChipStyle::Filter
            selected=Signal::derive(move || only.get() == pick)
            on:click=move |_| only.set(pick)
        >
            {move || format!("{label} · {}", tally())}
        </Chip>
    }
}

/// "11 loose ends in 8 pages".
fn summary(groups: &[PageEnds]) -> String {
    let rows = groups.iter().map(|group| group.rows.len()).sum();
    format!(
        "{} in {}",
        count(rows, "loose end", "loose ends"),
        count(groups.len(), "page", "pages")
    )
}

/// One page: its title as a link, then its loose ends.
fn group_view(group: PageEnds) -> impl IntoView {
    let PageEnds { page, title, rows } = group;
    let label = if title.trim().is_empty() {
        "Untitled".to_owned()
    } else {
        title
    };
    view! {
        <section class="wa-loose__group">
            <a class="wa-loose__page" href=page_href(page)>
                <span class="wa-loose__title">{label}</span>
                <span class="wa-loose__count">{rows.len()}</span>
            </a>
            <div class="wa-list wa-list--inset">{rows.into_iter().map(row_view).collect_view()}</div>
        </section>
    }
}

/// One TK or comment, opening the page at its place.
fn row_view(row: LooseEndRow) -> impl IntoView {
    let mark = if row.is_tk {
        Either::Left(view! { <span class="wa-tk wa-loose__tk" aria-label="TK">"TK"</span> })
    } else {
        Either::Right(
            view! { <span class="wa-loose__note" aria-label="Comment"><Icon name="sticky_note_2" /></span> },
        )
    };
    let text = if row.text.trim().is_empty() {
        "(empty)".to_owned()
    } else {
        row.text
    };
    view! {
        <a class="wa-list-item wa-loose__row" href=page_at(row.page, row.offset)>
            <span class="wa-list-item__leading">{mark}</span>
            <span class="wa-list-item__text"><span class="wa-loose__text">{text}</span></span>
            <Icon name="chevron_right" class="wa-loose__go" />
        </a>
    }
}

#[cfg(test)]
mod tests {
    use wa_api::LooseEndRow;
    use wa_domain::PageId;

    use super::{Only, by_page, keeps};

    fn row(page: u8, is_tk: bool, text: &str) -> LooseEndRow {
        LooseEndRow {
            page: PageId::from_bytes([page; 16]),
            title: format!("Page {page}"),
            is_tk,
            text: text.to_owned(),
            offset: 0,
        }
    }

    #[test]
    fn rows_group_by_page_in_first_seen_order() {
        let rows = vec![row(2, true, "a"), row(1, false, "b"), row(2, false, "c")];
        let groups = by_page(rows);
        let shape: Vec<(String, usize)> = groups
            .iter()
            .map(|group| (group.title.clone(), group.rows.len()))
            .collect();
        assert_eq!(
            shape,
            [("Page 2".to_owned(), 2), ("Page 1".to_owned(), 1)],
            "grouped"
        );
    }

    #[test]
    fn filters_and_words_narrow_the_rows() {
        let tk = row(1, true, "TK the ferry's name");
        let note = row(1, false, "check the tide tables");
        assert!(keeps(&tk, Only::Tks, ""), "tk kept");
        assert!(!keeps(&note, Only::Tks, ""), "comment dropped");
        assert!(keeps(&note, Only::Comments, " TIDE "), "words ignore case");
        assert!(keeps(&note, Only::All, "page 1"), "title matches");
        assert!(!keeps(&tk, Only::All, "lantern"), "no match");
    }
}
