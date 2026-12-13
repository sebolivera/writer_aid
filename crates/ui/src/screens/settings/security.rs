//! Security: auto-lock delay, the passphrase and its re-key, fingerprint unlock and quick lock (Android), the privacy
//! shield, Lock now.

use leptos::prelude::{
    AddAnyAttr, AriaAttributes, ClassAttribute, CollectView, ElementChild, IntoView, OnAttribute,
    PropAttribute, Signal, With, component, event_target_value, view,
};

use super::fingerprint::FingerprintRows;
use super::passphrase::PassphraseRows;
use super::row::{Row, Section, SwitchRow};
use crate::components::{Button, ButtonStyle};
use crate::state::use_app;

/// The auto-lock delays offered, in minutes.
const LOCK_MINUTES: [u16; 5] = [5, 10, 15, 30, 60];

/// The security section.
#[component]
pub fn Security() -> impl IntoView {
    let app = use_app();
    let minutes = move || app.settings.with(|s| s.auto_lock_minutes.to_string());
    let choose = move |event| {
        if let Ok(chosen) = event_target_value(&event).parse::<u16>() {
            app.edit_settings(|s| s.auto_lock_minutes = chosen);
        }
    };
    let options = LOCK_MINUTES
        .iter()
        .map(
            |delay| view! { <option value=delay.to_string()>{format!("{delay} minutes")}</option> },
        )
        .collect_view();
    view! {
        <Section id="security" title="Security">
            <Row title="Lock after" detail="Minutes without a tap or a key press.">
                <select class="wa-select" aria-label="Lock after" prop:value=minutes on:change=choose>
                    {options}
                </select>
            </Row>
            <PassphraseRows />
            <FingerprintRows />
            <SwitchRow
                title="Privacy shield"
                detail="On Android, keeps your writing out of screenshots, recent apps and on-screen assistants."
                checked=Signal::derive(move || app.settings.with(|s| s.privacy_shield))
                on_toggle=move |on| app.edit_settings(|s| s.privacy_shield = on)
            />
            <Row title="Lock now" detail="Wipes the keys from memory until you unlock again.">
                <Button variant=ButtonStyle::Tonal icon="lock" on:click=move |_| app.lock_now()>"Lock"</Button>
            </Row>
        </Section>
    }
}
