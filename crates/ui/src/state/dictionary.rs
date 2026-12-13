//! The words added to the spelling dictionary: kept encrypted in the vault (`dictionary.*`
//! calls), mirrored here for the editor and Settings. Get it with [`use_dictionary`].

use leptos::prelude::{Get, Read, RwSignal, Set, provide_context, use_context};
use leptos::task::spawn_local;
use wa_api::{AddWord, ClearDictionary, GetDictionary};

use super::AppState;

/// The added words, sorted, as the vault last gave them.
#[derive(Clone, Copy, Debug)]
pub struct Dictionary {
    words: RwSignal<Vec<String>>,
}

/// The dictionary from context, made on first use.
pub fn use_dictionary() -> Dictionary {
    use_context::<Dictionary>().unwrap_or_else(|| {
        let made = Dictionary {
            words: RwSignal::new(Vec::new()),
        };
        provide_context(made);
        made
    })
}

impl Dictionary {
    /// The words (tracked).
    pub fn words(self) -> Vec<String> {
        self.words.get()
    }

    /// How many words (tracked).
    pub fn len(self) -> usize {
        self.words.read().len()
    }

    /// Whether there is none (tracked).
    pub fn is_empty(self) -> bool {
        self.len() == 0
    }

    /// Reloads the words (on opening a page, and after a sync).
    pub fn refresh(self, app: AppState) {
        spawn_local(async move {
            if let Ok(words) = app.call(&GetDictionary).await {
                self.words.set(words);
            }
        });
    }

    /// Adds a word the writer chose "Add to dictionary" on.
    pub fn add(self, app: AppState, word: String) {
        spawn_local(async move {
            match app.call(&AddWord { word }).await {
                Ok(words) => self.words.set(words),
                Err(error) => app.toasts.error(&error),
            }
        });
    }

    /// Removes every added word, on every device once synced.
    pub fn clear(self, app: AppState) {
        spawn_local(async move {
            match app.call(&ClearDictionary).await {
                Ok(words) => self.words.set(words),
                Err(error) => app.toasts.error(&error),
            }
        });
    }
}
