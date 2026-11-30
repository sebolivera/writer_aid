//! Recent pages: the five most recently changed manuscript, story-bible and note pages.

use leptos::prelude::{
    AriaAttributes, ClassAttribute, CollectView, ElementChild, Get, IntoView, component, view,
};
use wa_api::PageSummary;

use super::super::search::kit::{kind_name, page_href, page_mark};
use super::DeskData;
use crate::clock;

/// How many pages the list shows.
const SHOWN: usize = 5;

/// The `count` newest pages; among equals, the longer one first.
pub fn newest(mut pages: Vec<PageSummary>, count: usize) -> Vec<PageSummary> {
    pages.sort_by(|a, b| {
        b.updated
            .cmp(&a.updated)
            .then_with(|| b.words.cmp(&a.words))
    });
    pages.truncate(count);
    pages
}

/// The recent pages, once the binder and the wiki have arrived.
#[component]
pub fn RecentPages(
    /// The desk's data.
    data: DeskData,
) -> impl IntoView {
    move || {
        let mut pages = data.manuscript.get()?;
        pages.extend(data.others.get()?);
        let shown = newest(pages, SHOWN);
        (!shown.is_empty()).then(|| {
            view! {
                <section class="wa-desk__recent" aria-labelledby="wa-desk-recent">
                    <h3 class="wa-desk__heading" id="wa-desk-recent">"Recent pages"</h3>
                    <div class="wa-list wa-list--inset">{shown.into_iter().map(row).collect_view()}</div>
                </section>
            }
        })
    }
}

/// One page: status or kind, title, kind and synopsis, when it changed.
fn row(page: PageSummary) -> impl IntoView {
    let when = clock::ago(clock::now(), page.updated);
    let title = if page.title.trim().is_empty() {
        "Untitled".to_owned()
    } else {
        page.title
    };
    let kind = kind_name(page.kind.as_str());
    let about = if page.synopsis.trim().is_empty() {
        kind
    } else {
        format!("{kind} · {}", page.synopsis)
    };
    view! {
        <a class="wa-list-item wa-desk__page" href=page_href(page.id)>
            <span class="wa-list-item__leading">{page_mark(page.status, page.kind.as_str())}</span>
            <span class="wa-list-item__text">
                <span class="wa-list-item__headline">{title}</span>
                <span class="wa-list-item__supporting">{about}</span>
            </span>
            <span class="wa-list-item__trailing">{when}</span>
        </a>
    }
}

#[cfg(test)]
mod tests {
    use wa_api::PageSummary;
    use wa_domain::{KindKey, PageId, Timestamp};

    use super::newest;

    fn page(byte: u8, updated: i64, words: u32) -> PageSummary {
        PageSummary {
            id: PageId::from_bytes([byte; 16]),
            title: format!("Page {byte}"),
            kind: KindKey::new("scene").unwrap(),
            status: None,
            synopsis: String::new(),
            words,
            updated: Timestamp::from_millis(updated),
        }
    }

    #[test]
    fn newest_first_then_longest() {
        let pages = vec![
            page(1, 5, 10),
            page(2, 9, 0),
            page(3, 5, 900),
            page(4, 1, 0),
        ];
        let order: Vec<String> = newest(pages, 3).into_iter().map(|p| p.title).collect();
        assert_eq!(
            order,
            ["Page 2", "Page 3", "Page 1"],
            "by time, then words, cut to three"
        );
    }
}
