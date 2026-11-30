//! The building blocks of the settings screen: sections and rows.

use leptos::prelude::{
    AriaAttributes, Callback, Children, ClassAttribute, ElementChild, Get, GlobalAttributes,
    IntoView, MaybeProp, Signal, TextProp, component, view,
};

use crate::components::Switch;

/// A titled group of settings on one card; `id` is its anchor, such as `sync`.
#[component]
pub fn Section(
    /// Anchor and heading id prefix.
    id: &'static str,
    /// The heading.
    title: &'static str,
    /// The rows.
    children: Children,
) -> impl IntoView {
    let heading = format!("wa-settings-{id}");
    let labelled = heading.clone();
    view! {
        <section class="wa-settings__section" id=id aria-labelledby=labelled>
            <h2 class="wa-settings__heading" id=heading>{title}</h2>
            <div class="wa-settings__card">{children()}</div>
        </section>
    }
}

/// One setting: its name, a line of explanation, and the control (children). `stack`
/// puts the control under the text, for wide controls.
#[component]
pub fn Row(
    /// The setting's name.
    #[prop(into)]
    title: TextProp,
    /// One line of explanation.
    #[prop(optional, into)]
    detail: MaybeProp<String>,
    /// Control under the text instead of beside it.
    #[prop(optional)]
    stack: bool,
    /// The control.
    children: Children,
) -> impl IntoView {
    view! {
        <div class="wa-setting" class:wa-setting--stack=stack>
            <div class="wa-setting__text">
                <span class="wa-setting__title">{move || title.get()}</span>
                {move || detail.get().map(|text| view! { <span class="wa-setting__detail">{text}</span> })}
            </div>
            <div class="wa-setting__control">{children()}</div>
        </div>
    }
}

/// A setting switched by tapping anywhere on its row.
#[component]
pub fn SwitchRow(
    /// The setting's name.
    title: &'static str,
    /// One line of explanation.
    detail: &'static str,
    /// Whether it is on.
    #[prop(into)]
    checked: Signal<bool>,
    /// Called with the new state.
    #[prop(into)]
    on_toggle: Callback<bool>,
) -> impl IntoView {
    view! {
        <label class="wa-setting wa-setting--switch">
            <span class="wa-setting__text">
                <span class="wa-setting__title">{title}</span>
                <span class="wa-setting__detail">{detail}</span>
            </span>
            <Switch checked=checked on_toggle=on_toggle />
        </label>
    }
}
