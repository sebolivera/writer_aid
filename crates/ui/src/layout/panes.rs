//! Wide windows: drag handles on the edges of the page list and the Details panel. Sizes
//! are kept per device in `Settings.layout`.

use leptos::ev::{KeyboardEvent, PointerEvent};
use leptos::prelude::{
    AriaAttributes, ClassAttribute, Effect, Get, GetUntracked, GetValue, GlobalAttributes,
    IntoView, Memo, OnAttribute, Set, SetValue, StoredValue, Update, With, WithUntracked,
    component, view,
};
use wa_api::LayoutPrefs;
use wasm_bindgen::JsCast as _;

use super::Shell;
use crate::state::{AppState, use_app};

/// Narrowest and widest a pane may be, and its width after a reset (CSS pixels).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// Narrowest.
    pub min: u16,
    /// Widest.
    pub max: u16,
    /// After a double-click.
    pub reset: u16,
}

impl Limits {
    /// `width` kept within the limits.
    pub fn clamp(self, width: i32) -> u16 {
        let kept = width.clamp(i32::from(self.min), i32::from(self.max));
        u16::try_from(kept).unwrap_or(self.reset)
    }
}

/// Keyboard step; with Shift four times as much.
const STEP: i32 = 16;

/// The pane edge a handle moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    /// The right edge of the page list.
    List,
    /// The left edge of the Details panel.
    Details,
}

impl Edge {
    /// The limits of the pane this edge belongs to.
    pub const fn limits(self) -> Limits {
        match self {
            Self::List => Limits {
                min: 240,
                max: 480,
                reset: 320,
            },
            Self::Details => Limits {
                min: 260,
                max: 520,
                reset: 300,
            },
        }
    }

    /// The pane's width as stored in `layout`, unchecked.
    pub const fn width_of(self, layout: LayoutPrefs) -> u16 {
        match self {
            Self::List => layout.list_width,
            Self::Details => layout.details_width,
        }
    }

    /// The pane's width in `layout`, within its limits.
    pub fn width(self, layout: LayoutPrefs) -> u16 {
        self.limits().clamp(i32::from(self.width_of(layout)))
    }

    const fn set(self, layout: &mut LayoutPrefs, width: u16) {
        match self {
            Self::List => layout.list_width = width,
            Self::Details => layout.details_width = width,
        }
    }

    /// Moving right widens the list and narrows the Details panel.
    const fn sign(self) -> i32 {
        match self {
            Self::List => 1,
            Self::Details => -1,
        }
    }

    /// The width after moving the edge `dx` pixels right from `from`.
    pub fn dragged(self, from: u16, dx: i32) -> u16 {
        let moved = i32::from(from).saturating_add(self.sign().saturating_mul(dx));
        self.limits().clamp(moved)
    }

    /// The width after a key press on the handle, if the key resizes.
    pub fn keyed(self, from: u16, key: &str, big: bool) -> Option<u16> {
        let step = if big { STEP * 4 } else { STEP };
        let limits = self.limits();
        match key {
            "ArrowRight" => Some(self.dragged(from, step)),
            "ArrowLeft" => Some(self.dragged(from, -step)),
            "Home" => Some(limits.min),
            "End" => Some(limits.max),
            "Enter" => Some(limits.reset),
            _ => None,
        }
    }

    const fn label(self) -> &'static str {
        match self {
            Self::List => "Resize the page list",
            Self::Details => "Resize the details",
        }
    }
}

/// Keeps `shell.sizes` in step with the settings, which the handles write when they let go.
pub fn follow_settings(app: AppState, shell: Shell) {
    let saved = Memo::new(move |_| app.settings.with(|settings| settings.layout));
    Effect::new(move |_| shell.sizes.set(saved.get()));
}

/// Stores the shell's sizes in the settings of this device.
pub fn keep(app: AppState, shell: Shell) {
    let layout = shell.sizes.get_untracked();
    if app
        .settings
        .with_untracked(|settings| settings.layout != layout)
    {
        app.edit_settings(|settings| settings.layout = layout);
    }
}

/// Sets a pane's width now and stores it.
fn resize(app: AppState, shell: Shell, edge: Edge, width: u16) {
    shell.sizes.update(|layout| edge.set(layout, width));
    keep(app, shell);
}

/// The CSS variables giving the panes their widths.
pub fn style(layout: LayoutPrefs) -> String {
    format!(
        "--wa-list-width:{}px;--wa-details-width:{}px",
        Edge::List.width(layout),
        Edge::Details.width(layout)
    )
}

/// A drag handle on one pane edge: pointer, double-click to reset, arrow keys, Home and End.
#[component]
pub fn Splitter(
    /// The shell it resizes.
    shell: Shell,
    /// Which edge.
    edge: Edge,
) -> impl IntoView {
    let app = use_app();
    let grab = StoredValue::new(None::<(i32, u16)>);
    let width = move || edge.width(shell.sizes.get());
    let down = move |event: PointerEvent| grab_at(&event, grab, width());
    let moved = move |event: PointerEvent| {
        if let Some((x, from)) = grab.get_value() {
            let next = edge.dragged(from, event.client_x() - x);
            shell.sizes.update(|layout| edge.set(layout, next));
        }
    };
    let up = move |_event: PointerEvent| {
        if grab.get_value().is_some() {
            grab.set_value(None);
            keep(app, shell);
        }
    };
    let key = move |event: KeyboardEvent| {
        if let Some(next) = edge.keyed(width(), &event.key(), event.shift_key()) {
            event.prevent_default();
            resize(app, shell, edge, next);
        }
    };
    let limits = edge.limits();
    view! {
        <div
            class="wa-splitter"
            class:wa-splitter--details=edge == Edge::Details
            role="separator"
            tabindex="0"
            aria-orientation="vertical"
            aria-label=edge.label()
            title="Drag to resize; double-click to reset"
            aria-valuemin=limits.min
            aria-valuemax=limits.max
            aria-valuenow=width
            on:pointerdown=down
            on:pointermove=moved
            on:pointerup=up
            on:pointercancel=up
            on:dblclick=move |_| resize(app, shell, edge, limits.reset)
            on:keydown=key
        ></div>
    }
}

/// Starts a drag with the main button: the handle keeps the pointer until it lets go.
fn grab_at(event: &PointerEvent, grab: StoredValue<Option<(i32, u16)>>, width: u16) {
    if event.button() != 0 {
        return;
    }
    event.prevent_default();
    if let Some(handle) = target(event) {
        let _captured = handle.set_pointer_capture(event.pointer_id());
    }
    grab.set_value(Some((event.client_x(), width)));
}

fn target(event: &PointerEvent) -> Option<web_sys::Element> {
    event.current_target()?.dyn_into::<web_sys::Element>().ok()
}

#[cfg(test)]
mod tests;
