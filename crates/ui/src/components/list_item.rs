//! List rows (`wa-list-item`): leading content, headline, supporting and trailing text.

use leptos::either::EitherOf3;
use leptos::prelude::{
    AriaAttributes, ClassAttribute, ElementChild, Get, IntoView, MaybeProp, StyleAttribute,
    TextProp, ViewFn, component, view,
};

use super::{Icon, aria_bool};

/// One row of a `wa-list`. A link with `href`, a button with `button` (add `on:click`),
/// plain text otherwise. `depth` indents binder rows; `current` marks the open page.
#[component]
pub fn ListItem(
    /// The main line.
    #[prop(into)]
    headline: TextProp,
    /// Up to two lines under it.
    #[prop(optional, into)]
    supporting: MaybeProp<String>,
    /// Short text at the end, such as a word count.
    #[prop(optional, into)]
    trailing: MaybeProp<String>,
    /// Leading icon name.
    #[prop(optional)]
    icon: Option<&'static str>,
    /// Leading content instead of an icon, such as a status dot.
    #[prop(optional, into)]
    leading: Option<ViewFn>,
    /// Makes the row a link to this address.
    #[prop(optional, into)]
    href: Option<String>,
    /// Makes the row a button.
    #[prop(optional)]
    button: bool,
    /// Marks the row as the page that is open.
    #[prop(optional, into)]
    current: MaybeProp<bool>,
    /// Indentation level in a tree.
    #[prop(optional)]
    depth: u32,
) -> impl IntoView {
    let body = move || {
        view! {
            {icon.map(|name| view! { <span class="wa-list-item__leading"><Icon name=name /></span> })}
            {leading.map(|lead| view! { <span class="wa-list-item__leading">{lead.run()}</span> })}
            <span class="wa-list-item__text">
                <span class="wa-list-item__headline">{move || headline.get()}</span>
                {move || supporting.get().map(|text| view! {
                    <span class="wa-list-item__supporting">{text}</span>
                })}
            </span>
            {move || trailing.get().map(|text| view! { <span class="wa-list-item__trailing">{text}</span> })}
        }
    };
    let style = (depth > 0).then(|| format!("--wa-depth: {depth}"));
    let marked = move || current.get().unwrap_or(false);
    match (href, button) {
        (Some(href), _) => EitherOf3::A(view! {
            <a class="wa-list-item" href=href style=style aria-current=move || marked().then_some("page")>
                {body()}
            </a>
        }),
        (None, true) => EitherOf3::B(view! {
            <button type="button" class="wa-list-item" style=style aria-pressed=move || current.get().map(aria_bool)>
                {body()}
            </button>
        }),
        (None, false) => EitherOf3::C(view! {
            <div class="wa-list-item" style=style>{body()}</div>
        }),
    }
}
