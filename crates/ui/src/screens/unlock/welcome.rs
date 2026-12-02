//! The first screen on a device without a vault. A Dropbox sign-in that still waits for its
//! code (the writer went Back from joining) is offered first.

use leptos::prelude::{
    AddAnyAttr, AriaAttributes, ClassAttribute, ElementChild, IntoView, RwSignal, Set, Show,
    component, view,
};

use super::flow::Step;
use crate::components::{Button, ButtonStyle};
use crate::state::{use_app, use_linking};

/// Create the first vault, join the one of another device, or recover one with 24 words.
#[component]
pub fn Welcome(
    /// The screen's step.
    step: RwSignal<Step>,
) -> impl IntoView {
    let linking = use_linking();
    linking.resume(use_app());
    let go_on = move |_| {
        linking.enter_code();
        step.set(Step::Join);
    };
    view! {
        <section class="wa-unlock__step" aria-labelledby="wa-welcome-title">
            <h2 class="wa-unlock__title" id="wa-welcome-title" tabindex="-1">"Welcome"</h2>
            <Show when=move || linking.is_waiting()>
                <div class="wa-choice">
                    <h3 class="wa-unlock__subtitle">"Linking Dropbox"</h3>
                    <p class="wa-unlock__text">"Your sign-in still waits for the code Dropbox showed."</p>
                    <Button icon="add_link" on:click=go_on>"Enter the code"</Button>
                </div>
            </Show>
            <div class="wa-choice">
                <h3 class="wa-unlock__subtitle">"This is my first device"</h3>
                <p class="wa-unlock__text">"Start a vault. One passphrase opens it, and everything is encrypted before it is saved."</p>
                <Button icon="add" on:click=move |_| step.set(Step::Create)>"Create a new vault"</Button>
            </div>
            <div class="wa-choice">
                <h3 class="wa-unlock__subtitle">"I already write on another device"</h3>
                <p class="wa-unlock__text">"Bring that vault here. Do not create a second one."</p>
                <Button icon="add_link" on:click=move |_| step.set(Step::Join)>"Join my existing vault"</Button>
            </div>
            <Button variant=ButtonStyle::Text on:click=move |_| step.set(Step::Recover)>
                "Lost the passphrase? Recover with 24 words"
            </Button>
        </section>
    }
}
