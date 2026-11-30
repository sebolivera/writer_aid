//! About: version, how encryption works, licenses.

use leptos::prelude::{ClassAttribute, ElementChild, IntoView, component, view};

use super::row::Section;
use crate::components::ListItem;

/// The about section.
#[component]
pub fn About() -> impl IntoView {
    view! {
        <Section id="about" title="About">
            <ListItem icon="edit_note" headline="Writer Aid" supporting=format!("Version {}", env!("CARGO_PKG_VERSION")) />
            <div class="wa-setting wa-setting--stack">
                <div class="wa-setting__text">
                    <span class="wa-setting__title">"How your words stay private"</span>
                </div>
                <ul class="wa-settings__lines">
                    <li>"Every page is encrypted on this device before it is saved (XChaCha20-Poly1305)."</li>
                    <li>"Your passphrase opens the key, and Argon2id makes guessing it slow."</li>
                    <li>"Sync moves only encrypted files with random names: the remote never sees your writing."</li>
                </ul>
            </div>
            <div class="wa-setting wa-setting--stack">
                <div class="wa-setting__text">
                    <span class="wa-setting__title">"Licenses"</span>
                    <span class="wa-setting__detail">
                        "Writer Aid: MIT or Apache-2.0. Literata and Atkinson Hyperlegible: SIL Open Font License 1.1. Material Symbols: Apache-2.0."
                    </span>
                </div>
            </div>
        </Section>
    }
}
