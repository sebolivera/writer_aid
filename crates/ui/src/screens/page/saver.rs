//! Saving the page screen's edits: one call at a time, the newest change of each page, kept
//! outside the screen so a save started just before leaving a page still lands.

pub mod queue;

use std::cell::RefCell;

use js_sys::Promise;
use leptos::prelude::{ArcRwSignal, Get, Set, WithUntracked};
use leptos::task::spawn_local;
use wa_api::{ApiError, EditableMeta, SaveMeta, Saved};
use wa_domain::{PageId, Timestamp};
use wasm_bindgen::JsValue;
use wasm_bindgen_futures::JsFuture;

use self::queue::{Job, Queue};
use super::changes;
use crate::backend::LocalFuture;
use crate::state::AppState;

/// How long [`settled`] waits for the queue at most, in 50 ms steps.
const SETTLE_STEPS: u32 = 60;

/// Where saving stands, for the top bar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SaveState {
    /// Everything is saved.
    #[default]
    Saved,
    /// A save is on its way.
    Saving,
    /// The last save failed; the change waits for [`retry`].
    Failed,
}

thread_local! {
    static QUEUE: RefCell<Queue> = RefCell::new(Queue::default());
    static STATE: ArcRwSignal<SaveState> = ArcRwSignal::new(SaveState::Saved);
    static LAST: ArcRwSignal<Option<(PageId, Saved)>> = ArcRwSignal::new(None);
}

fn with_queue<T>(change: impl FnOnce(&mut Queue) -> T) -> Option<T> {
    QUEUE.with(|cell| {
        cell.try_borrow_mut()
            .ok()
            .map(|mut queue| change(&mut queue))
    })
}

/// Where saving stands (tracked).
pub fn state() -> SaveState {
    STATE.with(Get::get)
}

/// The newest successful save (tracked): its page and the page's new word count.
pub fn last() -> Option<(PageId, Saved)> {
    LAST.with(Get::get)
}

/// Records `body` as the saved text of page `id`, just loaded, last updated at `updated`.
pub fn loaded(id: PageId, body: &str, updated: Timestamp) {
    with_queue(|queue| queue.loaded(id, body, updated));
}

/// Saves the text of page `id`, unless it is the text last saved or loaded.
pub fn body(app: AppState, id: PageId, text: String) {
    let queued = with_queue(|queue| queue.body(id, text));
    if queued == Some(true) {
        pump(app);
    }
}

/// Saves the metadata of page `id`.
pub fn meta(app: AppState, id: PageId, meta: EditableMeta) {
    with_queue(|queue| queue.meta(id, meta));
    pump(app);
}

/// Sends again what failed or waited for the vault to open.
pub fn retry(app: AppState) {
    pump(app);
}

/// Resolves once nothing waits to be saved (or after three seconds).
pub fn settled() -> LocalFuture<()> {
    Box::pin(async {
        for _step in 0..SETTLE_STEPS {
            let idle = with_queue(|queue| queue.idle());
            if idle.unwrap_or(true) {
                return;
            }
            let _slept: Result<JsValue, JsValue> = sleep(50).await;
        }
    })
}

fn sleep(millis: i32) -> JsFuture {
    let promise = Promise::new(&mut |resolve, _reject| {
        if let Some(window) = web_sys::window() {
            let _timer: Result<i32, JsValue> =
                window.set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, millis);
        }
    });
    JsFuture::from(promise)
}

fn pump(app: AppState) {
    let next = with_queue(Queue::take).flatten();
    let Some(job) = next else {
        return;
    };
    STATE.with(|state| state.set(SaveState::Saving));
    spawn_local(async move {
        let result = match &job {
            Job::Body(call) => app.call(call).await,
            Job::Meta(call) => app.call(call).await,
        };
        finish(app, job, result);
    });
}

fn finish(app: AppState, job: Job, result: Result<Saved, ApiError>) {
    let ok = result.is_ok();
    match result {
        Ok(saved) => {
            let id = job.id();
            with_queue(|queue| queue.saved(id, saved.updated));
            match &job {
                Job::Body(_) => app.refresh_sync(),
                Job::Meta(call) => refresh_titles(app, call),
            }
            LAST.with(|last| last.set(Some((id, saved))));
            changes::bump();
        },
        Err(error) => {
            with_queue(|queue| queue.requeue(job));
            if error != ApiError::Locked {
                app.toasts.error(&error);
            }
        },
    }
    let more = with_queue(Queue::done);
    if !ok {
        STATE.with(|state| state.set(SaveState::Failed));
    } else if more == Some(true) {
        pump(app);
    } else {
        STATE.with(|state| state.set(SaveState::Saved));
    }
}

/// Reloads the shared titles when a save renamed a page or changed its aliases.
fn refresh_titles(app: AppState, call: &SaveMeta) {
    let stale = app.titles.with_untracked(|titles| {
        titles
            .iter()
            .find(|entry| entry.id == call.id)
            .is_none_or(|entry| {
                entry.title != call.meta.title || entry.aliases != call.meta.aliases
            })
    });
    if stale {
        app.refresh_titles();
    }
}
