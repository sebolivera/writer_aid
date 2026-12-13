//! This device: forget the vault here (its copy and settings), keeping it in the sync place.
//!
//! `?forget` opens the dialog at start (for screenshots).

use leptos::prelude::{AddAnyAttr, IntoView, RwSignal, Set, component, view};

use super::forget::ForgetDialog;
use super::row::{Row, Section};
use crate::components::{Button, ButtonStyle};
use crate::start;

/// The "This device" section.
#[component]
pub fn ThisDevice() -> impl IntoView {
    let search = start::search();
    let open = RwSignal::new(start::pairs(&search).any(|(key, _value)| key == "forget"));
    view! {
        <Section id="device" title="This device">
            <Row title="Forget this vault on this device" detail="Removes this device's copy and its settings. The vault stays in your sync place.">
                <Button variant=ButtonStyle::Outlined icon="delete" on:click=move |_| open.set(true)>"Forget…"</Button>
            </Row>
        </Section>
        <ForgetDialog open=open />
    }
}
