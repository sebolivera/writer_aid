//! Cards: a surface grouping related content, with an optional header.

use leptos::prelude::{
    Children, ClassAttribute, ElementChild, Get, IntoView, MaybeProp, component, view,
};

use super::{Icon, join};

/// Look of a [`Card`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CardStyle {
    /// A low tonal surface.
    #[default]
    Plain,
    /// A stronger tonal surface.
    Filled,
    /// The page color with a hairline border.
    Outlined,
    /// Lifted by a shadow.
    Elevated,
}

impl CardStyle {
    const fn class(self) -> &'static str {
        match self {
            Self::Plain => "wa-card",
            Self::Filled => "wa-card wa-card--filled",
            Self::Outlined => "wa-card wa-card--outlined",
            Self::Elevated => "wa-card wa-card--elevated",
        }
    }
}

/// A card. With a `title` it gets a header (icon in a round avatar, title, subtitle).
#[component]
pub fn Card(
    /// Look.
    #[prop(optional)]
    variant: CardStyle,
    /// Header title.
    #[prop(optional, into)]
    title: Option<String>,
    /// A line under the title.
    #[prop(optional, into)]
    subtitle: MaybeProp<String>,
    /// Icon in the header's avatar.
    #[prop(optional)]
    icon: Option<&'static str>,
    /// Extra classes.
    #[prop(optional)]
    class: &'static str,
    /// The content.
    children: Children,
) -> impl IntoView {
    let header = title.map(|title| {
        view! {
            <div class="wa-card__header">
                {icon.map(|name| view! { <span class="wa-avatar"><Icon name=name /></span> })}
                <div>
                    <h3 class="wa-card__title">{title}</h3>
                    {move || subtitle.get().map(|text| view! { <p class="wa-card__subtitle">{text}</p> })}
                </div>
            </div>
        }
    });
    view! {
        <section class=join(variant.class(), class)>
            {header}
            {children()}
        </section>
    }
}
