//! What the page screen does with the editor's events: save, remember the cursor, follow
//! and create links, open web links, add words to this device's dictionary.

use std::rc::Rc;

use leptos::prelude::{GetUntracked, WithUntracked};
use leptos::task::spawn_local;
use wa_api::{CreatePage, OpenLink};
use wa_domain::{KindKey, PageId, builtin};

use super::editor::EditorEvent;
use super::session::PageState;
use super::{changes, lastopen, saver};
use crate::state::AppState;

/// Goes to an address inside the app.
pub type Go = Rc<dyn Fn(&str)>;

/// Answers one editor event for the page on screen.
pub fn handle(app: AppState, state: PageState, go: &Go, event: EditorEvent) {
    let Some(Some(id)) = state.id.try_get_untracked() else {
        return;
    };
    match event {
        EditorEvent::Change(text) => saver::body(app, id, text),
        EditorEvent::Cursor(offset) => lastopen::remember(app, id, offset),
        EditorEvent::OpenLink(target) => {
            if let Ok(target) = target.parse::<PageId>() {
                go(&format!("/page/{target}"));
            }
        },
        EditorEvent::CreateLink(title) => create_note(app, title),
        EditorEvent::OpenUrl(url) => spawn_local(async move {
            if let Err(error) = app.call(&OpenLink { url }).await {
                app.toasts.error(&error);
            }
        }),
        EditorEvent::AddWord(word) => {
            if !app
                .settings
                .with_untracked(|s| s.editor.dictionary.contains(&word))
            {
                app.edit_settings(|s| add_word(&mut s.editor.dictionary, &word));
            }
        },
    }
}

/// Most words kept in a device's dictionary; the oldest go first beyond it.
const MAX_WORDS: usize = 5000;

/// Adds `word` to the added words, once; empty or overlong words are ignored.
pub fn add_word(words: &mut Vec<String>, word: &str) {
    let word = word.trim();
    if word.is_empty() || word.chars().count() > 64 || words.iter().any(|w| w == word) {
        return;
    }
    words.push(word.to_owned());
    if words.len() > MAX_WORDS {
        words.drain(..words.len() - MAX_WORDS);
    }
}

/// Creates the note a new link points to, and says so.
fn create_note(app: AppState, title: String) {
    let Ok(kind) = KindKey::new(builtin::NOTE) else {
        return;
    };
    let call = CreatePage {
        kind,
        title,
        parent: None,
        after: None,
    };
    spawn_local(async move {
        match app.call(&call).await {
            Ok(_page) => {
                app.toasts
                    .show(format!("Created “{}” as a note", call.title.trim()));
                app.refresh_titles();
                changes::bump();
            },
            Err(error) => app.toasts.error(&error),
        }
    });
}

#[cfg(test)]
mod tests {
    use super::{MAX_WORDS, add_word};

    #[test]
    fn words_are_added_once_and_capped() {
        let mut words = Vec::new();
        add_word(&mut words, " Iris ");
        add_word(&mut words, "Iris");
        add_word(&mut words, "");
        add_word(&mut words, &"x".repeat(65));
        assert_eq!(words, ["Iris"]);
        for n in 0..MAX_WORDS {
            add_word(&mut words, &format!("w{n}"));
        }
        assert_eq!(words.len(), MAX_WORDS);
        assert_eq!(
            words.first().map(String::as_str),
            Some("w0"),
            "the oldest went"
        );
    }
}
