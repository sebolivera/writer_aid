//! The first screen on a device without a vault.

use leptos::prelude::{
    AddAnyAttr, AriaAttributes, ClassAttribute, ElementChild, IntoView, RwSignal, Set, component,
    view,
};

use super::Step;
use crate::components::{Button, ButtonStyle};

/// Create a vault, or recover one with the 24 words.
#[component]
pub fn Welcome(
    /// The screen's step.
    step: RwSignal<Step>,
) -> impl IntoView {
    view! {
        <section class="wa-unlock__step" aria-labelledby="wa-welcome-title">
            <h2 class="wa-unlock__title" id="wa-welcome-title">"Welcome"</h2>
            <p class="wa-unlock__text">
                "One passphrase opens your vault on this device. Everything in it is encrypted before it is saved."
            </p>
            <div class="wa-unlock__actions">
                <Button icon="add" on:click=move |_| step.set(Step::Create)>"Create vault"</Button>
                <Button variant=ButtonStyle::Outlined on:click=move |_| step.set(Step::Recover)>
                    "Recover with 24 words"
                </Button>
            </div>
        </section>
    }
}
