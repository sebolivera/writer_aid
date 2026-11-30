//! The outline of the book on wide windows: parts and chapters as headings, their scenes as
//! cards with status, synopsis and words. A card opens its page.

use leptos::prelude::{
    ClassAttribute, CollectView, ElementChild, Get, IntoAny, IntoView, Memo, With, component, view,
};

use super::state::use_outline;
use super::tree::Row;
use crate::components::{EmptyState, StatusDot, TopBar, status_name};
use crate::screens::page::text::{count, shown_title, words};
use crate::state::use_app;

/// A stretch of the outline.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Block {
    /// A part or chapter, as a heading.
    Heading(Box<Row>),
    /// Pages without children that follow each other, as cards.
    Cards(Vec<Row>),
}

/// The rows as headings (rows with children) and runs of cards (the others).
pub fn blocks(rows: &[Row]) -> Vec<Block> {
    let mut out: Vec<Block> = Vec::new();
    for row in rows {
        if row.children > 0 {
            out.push(Block::Heading(Box::new(row.clone())));
        } else if let Some(Block::Cards(cards)) = out.last_mut() {
            cards.push(row.clone());
        } else {
            out.push(Block::Cards(vec![row.clone()]));
        }
    }
    out
}

/// The outline screen.
#[component]
pub fn Board() -> impl IntoView {
    let app = use_app();
    let outline = use_outline(app);
    let title = move || {
        outline.with(|o| {
            o.as_ref()
                .and_then(|o| o.book.as_ref())
                .map_or_else(|| "Outline".to_owned(), |b| shown_title(&b.title))
        })
    };
    let parts = Memo::new(move |_| outline.with(|o| o.as_ref().map(|o| blocks(&o.rows))));
    let body = move || {
        match parts.get() {
        Some(parts) if !parts.is_empty() => parts.into_iter().map(block).collect_view().into_any(),
        Some(_) => view! {
            <EmptyState icon="segment" title="Nothing to outline yet" body="Chapters and scenes appear here as cards." />
        }
        .into_any(),
        None => ().into_any(),
    }
    };
    view! {
        <TopBar title=title overline="Outline" />
        <div class="wa-pane__body wa-outline">{body}</div>
    }
}

fn block(part: Block) -> impl IntoView {
    match part {
        Block::Heading(row) => {
            let level = if row.depth == 0 {
                "wa-outline__heading wa-outline__heading--top"
            } else {
                "wa-outline__heading"
            };
            let synopsis = (!row.page.synopsis.is_empty()).then(|| row.page.synopsis.clone());
            view! {
                <header class=level>
                    <a class="wa-outline__title" href=format!("/page/{}", row.page.id)>{shown_title(&row.page.title)}</a>
                    <span class="wa-outline__count">{words(row.total)}</span>
                    {synopsis.map(|text| view! { <p class="wa-outline__synopsis">{text}</p> })}
                </header>
            }
            .into_any()
        },
        Block::Cards(rows) => view! {
            <div class="wa-outline__cards">{rows.iter().map(card).collect_view()}</div>
        }
        .into_any(),
    }
}

fn card(row: &Row) -> impl IntoView + use<> {
    let status = row.page.status.map(|status| {
        view! { <span class="wa-status-tag"><StatusDot status=status />{status_name(status)}</span> }
    });
    let total = if row.total == 0 {
        "No words yet".to_owned()
    } else {
        count(row.total)
    };
    view! {
        <a class="wa-card wa-card--outlined wa-outline__card" href=format!("/page/{}", row.page.id)>
            <span class="wa-outline__meta">{status}<span class="wa-outline__words">{total}</span></span>
            <span class="wa-outline__name">{shown_title(&row.page.title)}</span>
            <span class="wa-outline__text">{row.page.synopsis.clone()}</span>
        </a>
    }
}

#[cfg(test)]
mod tests {
    use wa_api::{PageSummary, TreeNode};
    use wa_domain::{KindKey, PageId, Timestamp};

    use super::{Block, blocks};
    use crate::screens::binder::tree::outline;

    fn node(n: u8, kind: &str, children: Vec<TreeNode>) -> TreeNode {
        TreeNode {
            page: PageSummary {
                id: PageId::from_bytes([n; 16]),
                title: String::new(),
                kind: KindKey::new(kind).unwrap(),
                status: None,
                synopsis: String::new(),
                words: 1,
                updated: Timestamp::from_millis(0),
            },
            children,
        }
    }

    #[test]
    fn headings_split_runs_of_cards() {
        let first = node(
            2,
            "chapter",
            vec![node(3, "scene", vec![]), node(4, "scene", vec![])],
        );
        let second = node(5, "chapter", vec![node(6, "scene", vec![])]);
        let tree = vec![node(1, "book", vec![first, second])];
        let shape: Vec<String> = blocks(&outline(&tree).rows)
            .iter()
            .map(|block| match block {
                Block::Heading(row) => format!("H{}", row.depth),
                Block::Cards(rows) => format!("C{}", rows.len()),
            })
            .collect();
        assert_eq!(
            shape,
            ["H0", "C2", "H0", "C1"],
            "chapters then their scenes"
        );
    }
}
