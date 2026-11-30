//! Common buttons: filled, tonal, outlined and text.

use leptos::prelude::{Children, ClassAttribute, ElementChild, IntoView, component, view};

use super::{Icon, join};

/// How much a [`Button`] stands out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonStyle {
    /// The one main action of a view.
    #[default]
    Filled,
    /// A secondary action that still deserves weight.
    Tonal,
    /// A medium-emphasis action.
    Outlined,
    /// A low-emphasis action, such as Cancel.
    Text,
}

impl ButtonStyle {
    const fn class(self) -> &'static str {
        match self {
            Self::Filled => "wa-btn wa-btn--filled",
            Self::Tonal => "wa-btn wa-btn--tonal",
            Self::Outlined => "wa-btn wa-btn--outlined",
            Self::Text => "wa-btn wa-btn--text",
        }
    }
}

/// A labelled button. Add `on:click` and `attr:disabled` where it is used.
#[component]
pub fn Button(
    /// Emphasis.
    #[prop(optional)]
    variant: ButtonStyle,
    /// Leading icon name.
    #[prop(optional)]
    icon: Option<&'static str>,
    /// Submits the surrounding form instead of being a plain button.
    #[prop(optional)]
    submit: bool,
    /// Extra classes.
    #[prop(optional)]
    class: &'static str,
    /// The label.
    children: Children,
) -> impl IntoView {
    view! {
        <button type=if submit { "submit" } else { "button" } class=join(variant.class(), class)>
            {icon.map(|name| view! { <Icon name=name /> })}
            {children()}
        </button>
    }
}
