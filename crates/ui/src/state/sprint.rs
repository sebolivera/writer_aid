//! The writing sprint, held in memory only: it ends when time is up, on Stop, or when the
//! vault locks. Its delta is the change in `stats.words` since it started.

pub mod timer;

use core::time::Duration;

use leptos::prelude::{
    Callback, Get, GetUntracked, GetValue, IntervalHandle, RwSignal, Set, SetValue, StoredValue,
    With, WithUntracked, provide_context, set_interval_with_handle, use_context,
};
use leptos::task::spawn_local;
use wa_api::{SessionState, WordTotal};

use self::timer::{FIRST_LENGTH, Sprint, clock_text, summary};
use super::AppState;
use crate::clock;

/// Seconds between two word counts while a sprint runs.
const COUNT_EVERY: i64 = 5;

/// The sprint, if one runs, and what its indicator shows. Cheap to copy.
#[derive(Clone, Copy, Debug)]
pub struct Sprints {
    current: RwSignal<Option<Sprint>>,
    now: RwSignal<i64>,
    words: RwSignal<u32>,
    last: RwSignal<u32>,
    dialog: RwSignal<bool>,
    ticker: StoredValue<Option<IntervalHandle>>,
}

/// The sprint from context (`App` provides it), for component bodies. Without a provider
/// (never in the app) it makes a fresh one.
pub fn use_sprint() -> Sprints {
    use_context::<Sprints>().unwrap_or_else(|| {
        let sprint = Sprints::default();
        provide_context(sprint);
        sprint
    })
}

impl Default for Sprints {
    fn default() -> Self {
        Self {
            current: RwSignal::new(None),
            now: RwSignal::new(0),
            words: RwSignal::new(0),
            last: RwSignal::new(FIRST_LENGTH),
            dialog: RwSignal::new(false),
            ticker: StoredValue::new(None),
        }
    }
}

impl Sprints {
    /// The running or paused sprint (tracked).
    pub fn current(self) -> Option<Sprint> {
        self.current.get()
    }

    /// Whether the sprint dialog is open (the page menu and the indicator open it).
    pub const fn dialog(self) -> RwSignal<bool> {
        self.dialog
    }

    /// The length chosen last in this session, in minutes (tracked).
    pub fn last_length(self) -> u32 {
        self.last.get()
    }

    /// Time left as "m:ss" (tracked).
    pub fn left_text(self) -> String {
        let now = self.now.get();
        self.current
            .with(|sprint| sprint.map_or_else(String::new, |s| clock_text(s.left(now))))
    }

    /// Net words written in this sprint so far (tracked).
    pub fn net(self) -> u32 {
        let words = self.words.get();
        self.current
            .with(|sprint| sprint.map_or(0, |s| s.net(words)))
    }

    /// Saves what waits, counts the vault's words and starts a sprint of `minutes`.
    pub fn start(self, app: AppState, minutes: u32) {
        self.last.set(minutes);
        let flush = app.before_lock.get_value();
        spawn_local(async move {
            if let Some(flush) = flush {
                flush().await;
            }
            match app.call(&WordTotal).await {
                Ok(words) => self.begin(app, Sprint::start(minutes, now(), words), words),
                Err(error) => app.toasts.error(&error),
            }
        });
    }

    /// Holds the clock, or lets it run again.
    pub fn toggle_pause(self) {
        let at = now();
        self.now.set(at);
        self.current.set(self.current.get_untracked().map(|sprint| {
            if sprint.is_paused() {
                sprint.resume(at)
            } else {
                sprint.pause(at)
            }
        }));
    }

    /// Ends the sprint early and says what it gave.
    pub fn stop(self, app: AppState) {
        self.finish(app, false);
    }

    /// Demo screenshots: `?sprint=running` shows one 312 words in, `?sprint=over` its end.
    pub fn preview(self, app: AppState) {
        if !cfg!(feature = "demo") {
            return;
        }
        let search = crate::start::search();
        let wanted = crate::start::pairs(&search)
            .find(|(key, _value)| *key == "sprint")
            .map(|(_key, value)| value.to_owned());
        match wanted.as_deref() {
            Some("over") => self.notice(app, true, 312, 25),
            Some("running") => spawn_local(async move {
                if let Ok(words) = app.call(&WordTotal).await {
                    let start = Sprint::start(25, now() - 7 * 60_000, words.saturating_sub(312));
                    self.begin(app, start, words);
                }
            }),
            _ => {},
        }
    }

    /// Shows `sprint` and ticks every second until it ends.
    fn begin(self, app: AppState, sprint: Sprint, words: u32) {
        self.end();
        self.words.set(words);
        self.now.set(now());
        self.current.set(Some(sprint));
        let ticker = set_interval_with_handle(move || self.tick(app), Duration::from_secs(1));
        self.ticker.set_value(ticker.ok());
    }

    /// One second: a lock ends the sprint quietly, time up ends it with its words.
    fn tick(self, app: AppState) {
        let at = now();
        self.now.set(at);
        let over = self.current.with_untracked(|s| s.map(|s| s.is_over(at)));
        if app.session_state() != Some(SessionState::Unlocked) || over.is_none() {
            self.end();
        } else if over == Some(true) {
            self.finish(app, true);
        } else if (at / 1000) % COUNT_EVERY == 0 {
            spawn_local(async move {
                if let Ok(words) = app.call(&WordTotal).await {
                    self.words.set(words);
                }
            });
        }
    }

    /// Ends the sprint, saves what waits and shows its words.
    fn finish(self, app: AppState, over: bool) {
        let Some(sprint) = self.current.get_untracked() else {
            return;
        };
        let minutes = if over {
            sprint.minutes
        } else {
            sprint.minutes_spent(now())
        };
        let known = self.words.get_untracked();
        self.end();
        let flush = app.before_lock.get_value();
        spawn_local(async move {
            if let Some(flush) = flush {
                flush().await;
            }
            let words = app.call(&WordTotal).await.unwrap_or(known);
            self.notice(app, over, sprint.net(words), minutes);
        });
    }

    /// "Sprint over: …" with Again (same length), or "Sprint stopped: …".
    fn notice(self, app: AppState, over: bool, words: u32, minutes: u32) {
        let text = summary(over, words, minutes);
        if over {
            let length = self.last.get_untracked();
            let again = Callback::new(move |()| self.start(app, length));
            app.toasts.with_action(text, "Again", again);
        } else {
            app.toasts.show(text);
        }
    }

    /// Forgets the sprint and stops the ticks.
    fn end(self) {
        if let Some(ticker) = self.ticker.get_value() {
            ticker.clear();
        }
        self.ticker.set_value(None);
        self.current.set(None);
    }
}

/// Now in milliseconds since the epoch.
fn now() -> i64 {
    clock::now().millis()
}
