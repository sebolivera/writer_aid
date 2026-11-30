//! The component gallery (`/gallery`, not linked anywhere): every component and variant in
//! the real shell, as a reference for screen builders and for screenshot review.

pub mod samples;

use leptos::prelude::{IntoAny, IntoView, component, view};

use super::PaneBody;
use crate::components::{IconButton, Menu, MenuItem, TopBar};
use crate::layout::use_inspector;

/// The gallery screen; it also fills the inspector on expanded windows.
#[component]
pub fn Gallery() -> impl IntoView {
    use_inspector(|| view! { <samples::Inspector /> }.into_any());
    view! {
        <TopBar title="Component gallery" overline="For builders" back="/">
            <IconButton icon="search" label="Search" />
            <Menu label="More">
                <MenuItem icon="edit" label="Rename" />
                <MenuItem icon="history" label="Snapshots" />
                <MenuItem icon="delete" label="Move to trash" danger=true />
            </Menu>
        </TopBar>
        <PaneBody class="wa-gallery">
            <samples::Actions />
            <samples::Inputs />
            <samples::Lists />
            <samples::Surfaces />
            <samples::Overlays />
        </PaneBody>
    }
}
