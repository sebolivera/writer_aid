//! Title search as the writer types: hits with highlights, arrow keys, Enter opens the
//! highlighted row, and a "Create “…”" row when no title or alias matches exactly.

use leptos::prelude::{
    Effect, Get, GetUntracked, GetValue, RwSignal, Set, SetValue, StoredValue, With, WithUntracked,
};
use leptos::task::spawn_local;
use leptos_router::NavigateOptions;
use wa_api::{CreatePage, SearchTitles, TitleHit};
use wa_domain::{KindKey, PageId, builtin};

use super::kit::page_href;
use crate::state::AppState;

/// What Enter opens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Choice {
    /// An existing page.
    Page(PageId),
    /// A new note with this title.
    Create(String),
}

/// The title search behind one field: the query, its hits and the highlighted row.
#[derive(Clone, Copy, Debug)]
pub struct TitleSearch {
    /// What the writer typed.
    pub query: RwSignal<String>,
    /// Hits for the newest query, best first.
    pub hits: RwSignal<Vec<TitleHit>>,
    /// The highlighted row; one past the hits means the "Create" row.
    pub active: RwSignal<usize>,
}

impl TitleSearch {
    /// Follows `query`, asking for up to `limit` hits; only the newest reply is kept.
    pub fn new(app: AppState, query: RwSignal<String>, limit: u32) -> Self {
        let search = Self {
            query,
            hits: RwSignal::new(Vec::new()),
            active: RwSignal::new(0),
        };
        let latest = StoredValue::new(0_u64);
        Effect::new(move |_| {
            let text = query.get();
            let ticket = latest.get_value().wrapping_add(1);
            latest.set_value(ticket);
            search.active.set(0);
            if text.trim().is_empty() {
                search.hits.set(Vec::new());
                return;
            }
            spawn_local(async move {
                let reply = app.call(&SearchTitles { query: text, limit }).await;
                if latest.get_value() == ticket {
                    match reply {
                        Ok(hits) => search.hits.set(hits),
                        Err(error) => app.toasts.error(&error),
                    }
                }
            });
        });
        search
    }

    /// Whether the "Create" row shows (tracked).
    pub fn offers_create(self) -> bool {
        let query = self.query.get();
        self.hits.with(|hits| offers_create(&query, hits))
    }

    /// Handles a key pressed in the field: arrows move the highlight, Enter opens it.
    pub fn key(self, key: &str) -> KeyOutcome {
        let query = self.query.get_untracked();
        let at = self.active.get_untracked();
        let (count, choice) = self.hits.with_untracked(|hits| {
            let create = usize::from(offers_create(&query, hits));
            let choice = hits.get(at).map_or_else(
                || (create == 1).then(|| Choice::Create(query.trim().to_owned())),
                |hit| Some(Choice::Page(hit.page.id)),
            );
            (hits.len() + create, choice)
        });
        match key {
            "ArrowDown" if count > 0 => self.active.set((at + 1) % count),
            "ArrowUp" if count > 0 => self.active.set((at + count - 1) % count),
            "Enter" => return choice.map_or(KeyOutcome::Handled, KeyOutcome::Open),
            _ => return KeyOutcome::Ignored,
        }
        KeyOutcome::Handled
    }
}

/// What a key pressed in a title search field did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeyOutcome {
    /// Not a key the search uses.
    Ignored,
    /// Used, nothing more to do (the highlight moved).
    Handled,
    /// Enter: open this.
    Open(Choice),
}

/// Whether to offer "Create": something typed and no title or alias equal to it.
pub fn offers_create(query: &str, hits: &[TitleHit]) -> bool {
    let wanted = query.trim().to_lowercase();
    let same = |text: &str| text.trim().to_lowercase() == wanted;
    !wanted.is_empty()
        && !hits
            .iter()
            .any(|hit| same(&hit.page.title) || hit.alias.as_deref().is_some_and(same))
}

/// Opens a choice: goes to the page, or creates the note and goes there.
pub fn open_choice(
    app: AppState,
    navigate: impl Fn(&str, NavigateOptions) + 'static,
    choice: Choice,
) {
    match choice {
        Choice::Page(id) => navigate(&page_href(id), NavigateOptions::default()),
        Choice::Create(title) => spawn_local(async move {
            let Ok(kind) = KindKey::new(builtin::NOTE) else {
                return;
            };
            let call = CreatePage {
                kind,
                title,
                parent: None,
                after: None,
            };
            match app.call(&call).await {
                Ok(id) => {
                    app.refresh_titles();
                    app.toasts.show("Created a new note.");
                    navigate(&page_href(id), NavigateOptions::default());
                },
                Err(error) => app.toasts.error(&error),
            }
        }),
    }
}

#[cfg(test)]
mod tests {
    use wa_api::{PageSummary, TitleHit};
    use wa_domain::{KindKey, PageId, Timestamp};

    use super::offers_create;

    fn hit(title: &str, alias: Option<&str>) -> TitleHit {
        TitleHit {
            page: PageSummary {
                id: PageId::from_bytes([7; 16]),
                title: title.to_owned(),
                kind: KindKey::new("character").unwrap(),
                status: None,
                synopsis: String::new(),
                words: 0,
                updated: Timestamp::from_millis(0),
            },
            alias: alias.map(str::to_owned),
            ranges: Vec::new(),
        }
    }

    #[test]
    fn create_is_offered_only_without_an_exact_match() {
        let hits = [hit("Iris Vantongeren", Some("the Archivist"))];
        assert!(offers_create("iris", &hits), "partial title");
        assert!(!offers_create(" iris vantongeren ", &hits), "same title");
        assert!(!offers_create("The archivist", &hits), "same alias");
        assert!(!offers_create("  ", &hits), "nothing typed");
        assert!(offers_create("Ilse", &[]), "no hits");
    }
}
