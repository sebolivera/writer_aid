//! The stack of open dialogs, sheets and menus, so the Android back button closes the top one.

use std::rc::Rc;

use leptos::prelude::{
    Effect, Get, GetValue, LocalStorage, RwSignal, SetValue, StoredValue, UpdateValue, on_cleanup,
};
#[cfg(not(feature = "demo"))]
use leptos::prelude::{Set, WithValue};

/// A screen's own Back; `true` leaves the app.
pub type OnBack = Rc<dyn Fn() -> bool>;

/// The Back of the screen that has its own (the unlock screen), shared through context.
#[derive(Clone, Copy, Debug)]
pub struct BackHook(pub StoredValue<Option<OnBack>, LocalStorage>);

impl Default for BackHook {
    fn default() -> Self {
        Self(StoredValue::new_local(None))
    }
}

/// Open overlays, newest last, each with the way to close it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Overlays {
    stack: StoredValue<Vec<(u64, RwSignal<bool>)>>,
    next: StoredValue<u64>,
}

impl Overlays {
    /// Keeps `open` on the stack while it is true, for the life of the calling component.
    pub fn track(self, open: RwSignal<bool>) {
        let id = self.next.get_value();
        self.next.set_value(id.wrapping_add(1));
        Effect::new(move |_| {
            let shown = open.get();
            self.stack.update_value(|stack| {
                stack.retain(|(entry, _open)| *entry != id);
                if shown {
                    stack.push((id, open));
                }
            });
        });
        on_cleanup(move || {
            self.stack
                .update_value(|stack| stack.retain(|(entry, _open)| *entry != id));
        });
    }

    /// Closes the newest overlay; `false` if none was open.
    #[cfg(not(feature = "demo"))]
    pub fn close_top(self) -> bool {
        let top = self
            .stack
            .with_value(|stack| stack.last().map(|(_id, open)| *open));
        top.inspect(|open| open.set(false)).is_some()
    }
}
