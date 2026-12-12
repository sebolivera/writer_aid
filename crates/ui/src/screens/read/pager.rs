//! Page turning in the reading view.
//!
//! The text flows into CSS columns one window wide (two side by side on wide windows), and
//! a page is one window's worth of columns. The page reached is remembered per reading, in
//! memory only, until the app closes.

use std::cell::RefCell;
use std::collections::BTreeMap;

use leptos::html;
use leptos::prelude::{Get as _, GetUntracked as _, NodeRef, RwSignal, Set as _};

/// Space between columns, as `column-gap` in `app-read.css`.
const GAP: f64 = 48.0;

thread_local! {
    /// Where each reading stopped: its key, the page and the pages there were.
    static PLACES: RefCell<BTreeMap<String, (usize, usize)>> = const { RefCell::new(BTreeMap::new()) };
}

/// The columns, the page on screen and how many there are.
#[derive(Clone, Copy, Debug)]
pub struct Pager {
    /// The element whose columns scroll.
    pub node: NodeRef<html::Div>,
    /// The page on screen, from 0.
    pub page: RwSignal<usize>,
    /// How many pages there are.
    pub pages: RwSignal<usize>,
    /// The reading this is, such as `all` or a page id.
    pub key: RwSignal<String>,
}

impl Pager {
    /// A pager for the reading named `key`.
    pub fn new(key: String) -> Self {
        Self {
            node: NodeRef::new(),
            page: RwSignal::new(0),
            pages: RwSignal::new(1),
            key: RwSignal::new(key),
        }
    }

    /// Counts the pages again (after a resize or new text), staying at the same place,
    /// or where this reading stopped last time.
    pub fn measure(self) {
        let Some(flow) = self.node.get_untracked() else {
            return;
        };
        let step = f64::from(flow.client_width()) + GAP;
        if step <= GAP {
            return;
        }
        let total = f64::from(flow.scroll_width()) + GAP;
        let pages = to_count((total / step - 0.01).ceil()).max(1);
        let (page, before) = self
            .place()
            .unwrap_or_else(|| (self.page.get_untracked(), self.pages.get_untracked()));
        let kept = page.saturating_mul(pages) / before.max(1);
        self.pages.set(pages);
        self.go(kept);
    }

    /// Shows page `page` (kept within the pages there are).
    pub fn go(self, page: usize) {
        let page = page.min(self.pages.get_untracked().saturating_sub(1));
        self.page.set(page);
        if let Some(flow) = self.node.get_untracked() {
            let step = f64::from(flow.client_width()) + GAP;
            flow.set_scroll_left(to_px(step * to_f64(page)));
        }
        PLACES.with(|places| {
            let key = self.key.get_untracked();
            places
                .borrow_mut()
                .insert(key, (page, self.pages.get_untracked()));
        });
    }

    /// Turns one page forward (`true`) or back.
    pub fn turn(self, forward: bool) {
        let page = self.page.get_untracked();
        if forward {
            self.go(page.saturating_add(1));
        } else {
            self.go(page.saturating_sub(1));
        }
    }

    /// "3 / 12".
    pub fn label(self) -> String {
        format!("{} / {}", self.page.get() + 1, self.pages.get())
    }

    /// Where this reading stopped earlier; taken once.
    fn place(self) -> Option<(usize, usize)> {
        let key = self.key.get_untracked();
        let fresh = self.page.get_untracked() == 0 && self.pages.get_untracked() == 1;
        fresh.then(|| PLACES.with(|places| places.borrow().get(&key).copied()))?
    }
}

fn to_count(value: f64) -> usize {
    format!("{value:.0}").parse().unwrap_or(1)
}

fn to_f64(value: usize) -> f64 {
    u32::try_from(value).map_or(f64::MAX, f64::from)
}

fn to_px(value: f64) -> i32 {
    format!("{value:.0}").parse().unwrap_or(0)
}
