//! Saving the page screen's edits: one call at a time, the newest change of each page, kept
//! outside the screen so a save started just before leaving a page still lands.

use std::cell::RefCell;

use js_sys::Promise;
use leptos::prelude::{ArcRwSignal, Get, Set, WithUntracked};
use leptos::task::spawn_local;
use wa_api::saving::{Job, SaveQueue, Showing};
use wa_api::{ApiError, EditableMeta, SaveMeta, Saved};
use wa_domain::{Page, PageId};
use wasm_bindgen::JsValue;
use wasm_bindgen_futures::JsFuture;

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
    static QUEUE: RefCell<SaveQueue> = RefCell::new(SaveQueue::default());
    static STATE: ArcRwSignal<SaveState> = ArcRwSignal::new(SaveState::Saved);
    static LAST: ArcRwSignal<Option<(PageId, Saved)>> = ArcRwSignal::new(None);
}

fn with_queue<T>(change: impl FnOnce(&mut SaveQueue) -> T) -> Option<T> {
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

/// The newest successful save (tracked): the page it was for, its new word count, and
/// the page that took it if that one was gone.
pub fn last() -> Option<(PageId, Saved)> {
    LAST.with(Get::get)
}

/// Takes in a page just loaded and answers what to show: never less than what is unsaved.
/// See [`SaveQueue::load`] for what the caller has to do first.
pub fn load(page: &Page) -> Option<Showing> {
    let meta = EditableMeta::of(&page.meta);
    with_queue(|queue| queue.load(page.id, &page.body, &meta))
}

/// The text to show for page `id`.
pub fn text(id: PageId) -> Option<String> {
    with_queue(|queue| queue.text(id).map(str::to_owned)).flatten()
}

/// The editor did not show the text it was given for page `id`.
pub fn not_shown(id: PageId) {
    with_queue(|queue| queue.not_shown(id));
}

/// How many saves succeeded: a load sent before the last one may be out of date.
pub fn saves() -> Option<u64> {
    with_queue(|queue| queue.saves())
}

/// Whether a change of page `id` is not saved yet.
pub fn unsaved(id: PageId) -> bool {
    with_queue(|queue| queue.unsaved(id)).unwrap_or(true)
}

/// The page screen is gone: forgets saved texts.
pub fn close() {
    with_queue(SaveQueue::close);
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
    if with_queue(|queue| queue.meta(id, meta)) == Some(true) {
        pump(app);
    }
}

/// Sends again what failed or waited for the vault to open.
pub fn retry(app: AppState) {
    with_queue(SaveQueue::retry);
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

/// Resolves after `millis` milliseconds (never outside a browser).
pub fn sleep(millis: i32) -> JsFuture {
    let promise = Promise::new(&mut |resolve, _reject| {
        if let Some(window) = web_sys::window() {
            let _timer: Result<i32, JsValue> =
                window.set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, millis);
        }
    });
    JsFuture::from(promise)
}

fn pump(app: AppState) {
    let next = with_queue(SaveQueue::take).flatten();
    let Some(job) = next else {
        return;
    };
    STATE.with(|state| state.set(SaveState::Saving));
    spawn_local(async move {
        let result = match &job {
            Job::Body(call) => app.call(call).await,
            Job::Meta(call) => app.call(&**call).await,
        };
        finish(app, &job, result);
    });
}

fn finish(app: AppState, job: &Job, result: Result<Saved, ApiError>) {
    let more = with_queue(|queue| match &result {
        Ok(saved) => queue.finished_with(job, saved),
        Err(_) => queue.finished(job, false),
    });
    match result {
        Ok(saved) => {
            app.refresh_sync();
            if let Job::Meta(call) = job {
                refresh_titles(app, call);
            }
            if saved.moved_to.is_some() {
                app.refresh_titles();
            }
            LAST.with(|last| last.set(Some((job.id(), saved))));
            changes::bump();
        },
        Err(error) => {
            if error != ApiError::Locked {
                app.toasts.error(&error);
            }
        },
    }
    if more == Some(true) {
        pump(app);
    } else {
        let failed = with_queue(|queue| queue.waiting()).unwrap_or(false);
        let state = if failed {
            SaveState::Failed
        } else {
            SaveState::Saved
        };
        STATE.with(|shown| shown.set(state));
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
