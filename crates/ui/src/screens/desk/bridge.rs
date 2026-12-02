//! The bridge card: what the writer said happens next, and "Continue writing". Without a
//! note it offers the last page; in a new vault it welcomes the writer.

use leptos::prelude::{
    AriaAttributes, ClassAttribute, ElementChild, Get, IntoAny, IntoView, With, component, view,
};
use wa_api::PageSummary;
use wa_domain::{BridgeNote, LastOpen, PageId, Timestamp, builtin};

use super::super::search::kit::{page_at, page_href};
use super::DeskData;
use crate::clock;
use crate::components::Icon;
use crate::state::use_app;

/// Where "Continue writing" leads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Resume {
    /// The page.
    pub page: PageId,
    /// Where the cursor was, in bytes, if known.
    pub cursor: Option<u32>,
}

impl Resume {
    /// The address that opens it.
    pub fn href(self) -> String {
        self.cursor
            .map_or_else(|| page_href(self.page), |at| page_at(self.page, at))
    }
}

/// The last open page (at its cursor), else the bridge note's page, else the most recently
/// changed manuscript page. Pages that are no longer `live` are skipped.
pub fn resume(
    last: Option<LastOpen>,
    noted: Option<PageId>,
    manuscript: &[PageSummary],
    live: impl Fn(PageId) -> bool,
) -> Option<Resume> {
    if let Some(open) = last.filter(|open| live(open.page)) {
        return Some(Resume {
            page: open.page,
            cursor: Some(open.cursor),
        });
    }
    if let Some(page) = noted.filter(|page| live(*page)) {
        return Some(Resume { page, cursor: None });
    }
    latest(manuscript).map(|page| Resume {
        page: page.id,
        cursor: None,
    })
}

/// The most recently changed page; scenes win ties, then the earlier page.
pub fn latest(pages: &[PageSummary]) -> Option<&PageSummary> {
    let rank = |page: &PageSummary| -> (Timestamp, bool) {
        (page.updated, page.kind.as_str() == builtin::SCENE)
    };
    pages.iter().fold(None, |best, page| match best {
        Some(kept) if rank(kept) >= rank(page) => Some(kept),
        _ => Some(page),
    })
}

/// The bridge card, once the note and the binder have arrived.
#[component]
pub fn BridgeCard(
    /// The desk's data.
    data: DeskData,
) -> impl IntoView {
    let app = use_app();
    move || {
        let (note, last) = data.bridge.get()?;
        let manuscript = data.manuscript.get()?;
        let noted = note.as_ref().and_then(|note| note.page);
        let (target, title) = app.titles.with(|titles| {
            let live = |id: PageId| titles.is_empty() || titles.iter().any(|entry| entry.id == id);
            let target = resume(last, noted, &manuscript, live);
            let title = target.and_then(|to| {
                titles
                    .iter()
                    .find(|entry| entry.id == to.page)
                    .map(|entry| entry.title.clone())
            });
            (target, title)
        });
        Some(match (note, target) {
            (Some(note), _) => noted_card(note, target, title).into_any(),
            (None, Some(to)) => resume_card(to, title).into_any(),
            (None, None) => welcome_card().into_any(),
        })
    }
}

/// "Continue writing", leading to `target`.
fn continue_link(target: Resume) -> impl IntoView {
    view! {
        <a class="wa-btn wa-btn--filled wa-desk__continue" href=target.href()>
            "Continue writing"
            <Icon name="chevron_right" />
        </a>
    }
}

fn noted_card(note: BridgeNote, target: Option<Resume>, title: Option<String>) -> impl IntoView {
    let when = clock::ago(clock::now(), note.written);
    let meta = title.map_or_else(
        || format!("Noted {when}"),
        |title| format!("Noted {when} · {title}"),
    );
    view! {
        <section class="wa-card wa-desk__bridge" aria-label="What happens next">
            <p class="wa-desk__eyebrow">"Last time, you said what happens next:"</p>
            <blockquote class="wa-desk__note">{note.text}</blockquote>
            <div class="wa-desk__bridge-foot">
                <p class="wa-desk__bridge-meta">{meta}</p>
                {target.map(continue_link)}
            </div>
        </section>
    }
}

fn resume_card(target: Resume, title: Option<String>) -> impl IntoView {
    view! {
        <section class="wa-card wa-desk__bridge" aria-label="Where you left off">
            <p class="wa-desk__eyebrow">"Pick up where you left off"</p>
            <p class="wa-desk__note">{title.unwrap_or_else(|| "Your last page".to_owned())}</p>
            <div class="wa-desk__bridge-foot">
                <p class="wa-desk__bridge-meta">"Stop for today leaves a note here for next time."</p>
                {continue_link(target)}
            </div>
        </section>
    }
}

fn welcome_card() -> impl IntoView {
    view! {
        <section class="wa-card wa-desk__bridge" aria-label="Welcome">
            <p class="wa-desk__eyebrow">"Welcome to your desk"</p>
            <p class="wa-desk__note">
                "Start a book in the binder, or capture a stray line. When you stop for the day, leave a note about what happens next: it will wait for you here."
            </p>
            <div class="wa-desk__bridge-foot">
                <a class="wa-btn wa-btn--text" href="/capture">"Capture a line"</a>
                <a class="wa-btn wa-btn--filled wa-desk__continue" href="/binder">"Open the binder"</a>
            </div>
        </section>
    }
}

#[cfg(test)]
mod tests {
    use wa_api::PageSummary;
    use wa_domain::{KindKey, LastOpen, PageId, Timestamp};

    use super::{Resume, latest, resume};

    fn page(byte: u8, kind: &str, updated: i64) -> PageSummary {
        PageSummary {
            id: PageId::from_bytes([byte; 16]),
            title: format!("Page {byte}"),
            kind: KindKey::new(kind).unwrap(),
            status: None,
            synopsis: String::new(),
            words: 0,
            updated: Timestamp::from_millis(updated),
        }
    }

    #[test]
    fn the_newest_page_wins_and_scenes_break_ties() {
        let pages = [
            page(1, "chapter", 5),
            page(2, "scene", 5),
            page(3, "scene", 5),
            page(4, "part", 1),
        ];
        assert_eq!(
            latest(&pages).map(|p| p.id),
            Some(pages[1].id),
            "first scene of the newest"
        );
        assert_eq!(latest(&[]).map(|p| p.id), None, "no pages");
    }

    #[test]
    fn resume_prefers_the_last_open_page_then_the_note() {
        let pages = [page(1, "scene", 9)];
        let last = LastOpen {
            page: PageId::from_bytes([7; 16]),
            cursor: 42,
            at: Timestamp::from_millis(1),
            extra: wa_domain::Extra::new(),
        };
        let noted = Some(PageId::from_bytes([8; 16]));
        let all = |_id: PageId| true;
        let to_last = Resume {
            page: last.page,
            cursor: Some(42),
        };
        assert_eq!(
            resume(Some(last.clone()), noted, &pages, all),
            Some(to_last),
            "last open"
        );
        let gone = |id: PageId| id != last.page;
        let to_note = noted.map(|page| Resume { page, cursor: None });
        assert_eq!(
            resume(Some(last.clone()), noted, &pages, gone),
            to_note,
            "trashed last page"
        );
        let to_newest = Some(Resume {
            page: pages[0].id,
            cursor: None,
        });
        assert_eq!(
            resume(None, None, &pages, all),
            to_newest,
            "newest manuscript page"
        );
        assert!(to_last.href().ends_with("?at=42"), "cursor in the address");
    }
}
