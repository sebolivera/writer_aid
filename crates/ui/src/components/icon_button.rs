//! Round icon-only buttons (standard, filled, tonal, outlined), optionally toggles or links.

use leptos::either::Either;
use leptos::prelude::{
    AriaAttributes, ClassAttribute, ElementChild, Get, GlobalAttributes, IntoView, MaybeProp,
    TextProp, component, view,
};

use super::{Icon, aria_bool, join};

/// Look of an [`IconButton`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IconButtonStyle {
    /// Just the icon.
    #[default]
    Standard,
    /// Ink background.
    Filled,
    /// Soft background.
    Tonal,
    /// Hairline ring.
    Outlined,
}

impl IconButtonStyle {
    const fn class(self) -> &'static str {
        match self {
            Self::Standard => "wa-icon-btn",
            Self::Filled => "wa-icon-btn wa-icon-btn--filled",
            Self::Tonal => "wa-icon-btn wa-icon-btn--tonal",
            Self::Outlined => "wa-icon-btn wa-icon-btn--outlined",
        }
    }
}

/// An icon button with an accessible name (also its tooltip). With `pressed` it is a
/// toggle (`aria-pressed`); with `href` it is a link. Add `on:click` where it is used.
#[component]
pub fn IconButton(
    /// Icon name.
    #[prop(into)]
    icon: TextProp,
    /// What the button does, for screen readers and the tooltip.
    #[prop(into)]
    label: TextProp,
    /// Look.
    #[prop(optional)]
    variant: IconButtonStyle,
    /// Toggle state; unset for a plain button.
    #[prop(optional, into)]
    pressed: MaybeProp<bool>,
    /// Makes it a link to this address.
    #[prop(optional, into)]
    href: Option<String>,
    /// Extra classes.
    #[prop(optional)]
    class: &'static str,
) -> impl IntoView {
    let classes = join(variant.class(), class);
    let tip = label.clone();
    match href {
        Some(href) => Either::Left(view! {
            <a class=classes href=href aria-label=move || label.get() title=move || tip.get()>
                <Icon name=icon />
            </a>
        }),
        None => Either::Right(view! {
            <button
                type="button"
                class=classes
                aria-label=move || label.get()
                title=move || tip.get()
                aria-pressed=move || pressed.get().map(aria_bool)
            >
                <Icon name=icon />
            </button>
        }),
    }
}
