//! The calm placeholder of an empty list or pane.

use leptos::prelude::{
    Children, ClassAttribute, ElementChild, IntoView, TextProp, component, view,
};

use super::Icon;

/// An icon, a title, one sentence, and optional actions as children.
#[component]
pub fn EmptyState(
    /// Icon name.
    icon: &'static str,
    /// A short title, such as "All filed".
    #[prop(into)]
    title: TextProp,
    /// One sentence saying what will appear here.
    #[prop(into)]
    body: TextProp,
    /// Buttons below the text.
    #[prop(optional)]
    children: Option<Children>,
) -> impl IntoView {
    view! {
        <div class="wa-empty">
            <div class="wa-empty__icon">
                <Icon name=icon />
            </div>
            <h2 class="wa-empty__title">{move || title.get()}</h2>
            <p class="wa-empty__body">{move || body.get()}</p>
            {children.map(|actions| view! { <div class="wa-empty__actions">{actions()}</div> })}
        </div>
    }
}
