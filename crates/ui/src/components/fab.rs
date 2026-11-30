//! The floating action button: the one key action of a screen, such as Capture.

use leptos::either::Either;
use leptos::prelude::{AriaAttributes, ClassAttribute, ElementChild, IntoView, component, view};

use super::{Icon, join};

/// Look of a [`Fab`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FabStyle {
    /// Just the icon; the label names it for screen readers.
    #[default]
    Icon,
    /// Icon and label.
    Extended,
    /// Icon and label in deep ink, for the single most important action.
    Ink,
}

impl FabStyle {
    const fn class(self) -> &'static str {
        match self {
            Self::Icon => "wa-fab",
            Self::Extended => "wa-fab wa-fab--extended",
            Self::Ink => "wa-fab wa-fab--extended wa-fab--ink",
        }
    }
}

/// A FAB; `href` makes it a link.
#[component]
pub fn Fab(
    /// Icon name.
    icon: &'static str,
    /// What it does.
    label: &'static str,
    /// Look.
    #[prop(optional)]
    variant: FabStyle,
    /// Makes it a link to this address.
    #[prop(optional)]
    href: Option<&'static str>,
    /// Extra classes, such as `wa-app__fab`.
    #[prop(optional)]
    class: &'static str,
) -> impl IntoView {
    let classes = join(variant.class(), class);
    let shows_label = variant != FabStyle::Icon;
    let name = (!shows_label).then_some(label);
    let text = shows_label.then_some(label);
    match href {
        Some(href) => Either::Left(view! {
            <a class=classes href=href aria-label=name>
                <Icon name=icon />
                {text}
            </a>
        }),
        None => Either::Right(view! {
            <button type="button" class=classes aria-label=name>
                <Icon name=icon />
                {text}
            </button>
        }),
    }
}
