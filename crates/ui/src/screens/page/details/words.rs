//! Tags and aliases: short words as chips, each removable, and a box that adds one on Enter
//! or a comma. Saved at once with the metadata.

use leptos::ev::KeyboardEvent;
use leptos::prelude::{
    AriaAttributes, BindAttribute, ClassAttribute, CollectView, ElementChild, Get, GetUntracked,
    GlobalAttributes, IntoView, Memo, OnAttribute, RwSignal, Set, With, component, view,
};
use wa_api::EditableMeta;

use super::super::session::PageState;
use crate::components::Icon;
use crate::state::use_app;

/// Which list of words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WordList {
    /// Free tags.
    Tags,
    /// Other names the page goes by (for links and search).
    Aliases,
}

impl WordList {
    const fn of(self, meta: &mut EditableMeta) -> &mut Vec<String> {
        match self {
            Self::Tags => &mut meta.tags,
            Self::Aliases => &mut meta.aliases,
        }
    }

    fn read(self, meta: &EditableMeta) -> Vec<String> {
        match self {
            Self::Tags => meta.tags.clone(),
            Self::Aliases => meta.aliases.clone(),
        }
    }

    const fn label(self) -> &'static str {
        match self {
            Self::Tags => "Tags",
            Self::Aliases => "Also called",
        }
    }

    const fn hint(self) -> &'static str {
        match self {
            Self::Tags => "Add a tag",
            Self::Aliases => "Add another name",
        }
    }
}

/// Adds `word` (trimmed) unless it is empty or already there, ignoring case.
pub fn add_word(words: &mut Vec<String>, word: &str) -> bool {
    let word = word.trim().trim_matches(',').trim();
    let known = words
        .iter()
        .any(|known| known.to_lowercase() == word.to_lowercase());
    if word.is_empty() || known {
        return false;
    }
    words.push(word.to_owned());
    true
}

/// The chips of one list and the box that adds to it.
#[component]
pub fn Words(
    /// The page on screen.
    state: PageState,
    /// Tags or aliases.
    list: WordList,
) -> impl IntoView {
    let app = use_app();
    let draft = RwSignal::new(String::new());
    let words = Memo::new(move |_| state.meta.with(|meta| list.read(meta)));
    let add = move || {
        let word = draft.get_untracked();
        let mut next = words.get_untracked();
        if add_word(&mut next, &word) {
            state.edit(app, false, move |meta| *list.of(meta) = next);
        }
        draft.set(String::new());
    };
    let keys = move |event: KeyboardEvent| {
        if matches!(event.key().as_str(), "Enter" | ",") {
            event.prevent_default();
            add();
        }
    };
    let chips = move || chips(state, list, words.get());
    view! {
        <div class="wa-sheet-field">
            <span class="wa-sheet-field__label">{list.label()}</span>
            <div class="wa-sheet-pills">
                {chips}
                <input
                    class="wa-details__add"
                    placeholder=list.hint()
                    aria-label=list.hint()
                    autocomplete="off"
                    enterkeyhint="done"
                    bind:value=draft
                    on:keydown=keys
                    on:blur=move |_| add()
                />
            </div>
        </div>
    }
}

/// One removable chip per word.
fn chips(state: PageState, list: WordList, words: Vec<String>) -> impl IntoView {
    let app = use_app();
    words
        .into_iter()
        .map(|word| {
            let gone = word.clone();
            let remove = move |_| {
                let gone = gone.clone();
                state.edit(app, false, move |meta| list.of(meta).retain(|known| *known != gone));
            };
            view! {
                <span class="wa-chip wa-chip--assist wa-sheet-pill">
                    <span class="wa-sheet-pill__link"><span class="wa-sheet-pill__title">{word}</span></span>
                    <button type="button" class="wa-sheet-pill__remove" aria-label="Remove" title="Remove" on:click=remove>
                        <Icon name="close" />
                    </button>
                </span>
            }
        })
        .collect_view()
}

#[cfg(test)]
mod tests {
    use super::add_word;

    #[test]
    fn words_are_trimmed_and_unique() {
        let mut words = vec!["Keeper".to_owned()];
        assert!(!add_word(&mut words, " keeper "), "same word, other case");
        assert!(!add_word(&mut words, " , "), "blank");
        assert!(add_word(&mut words, "the Captain,"), "comma dropped");
        assert_eq!(words, ["Keeper", "the Captain"], "kept in order");
    }
}
