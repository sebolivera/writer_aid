//! Names and colors of the kinds of marks, shared by the reading view and the queue.

use leptos::prelude::{
    AriaAttributes, ClassAttribute, CollectView, ElementChild, Get, GlobalAttributes, IntoView,
    OnAttribute, RwSignal, Set, component, view,
};
use wa_domain::MarkKind;

use crate::components::aria_bool;

/// What the writer reads on a kind.
pub const fn kind_name(kind: MarkKind) -> &'static str {
    match kind {
        MarkKind::Fix => "Fix",
        MarkKind::Cut => "Cut",
        MarkKind::Check => "Check fact",
        MarkKind::Idea => "Idea",
        MarkKind::Good => "Good",
    }
}

/// The class giving a kind its color, such as `wa-markkind--fix`.
pub const fn kind_class(kind: MarkKind) -> &'static str {
    match kind {
        MarkKind::Fix => "wa-markkind--fix",
        MarkKind::Cut => "wa-markkind--cut",
        MarkKind::Check => "wa-markkind--check",
        MarkKind::Idea => "wa-markkind--idea",
        MarkKind::Good => "wa-markkind--good",
    }
}

/// One button per kind; the chosen one is pressed.
#[component]
pub fn KindPick(
    /// The chosen kind.
    kind: RwSignal<MarkKind>,
) -> impl IntoView {
    let buttons = MarkKind::ALL
        .into_iter()
        .map(|each| {
            view! {
                <button
                    type="button"
                    class=format!("wa-markkind {}", kind_class(each))
                    aria-pressed=move || aria_bool(kind.get() == each)
                    on:click=move |_| kind.set(each)
                >
                    <span class="wa-markkind__dot"></span>
                    {kind_name(each)}
                </button>
            }
        })
        .collect_view();
    view! { <div class="wa-markkinds" role="group" aria-label="Kind of mark">{buttons}</div> }
}
