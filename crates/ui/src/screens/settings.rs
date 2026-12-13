//! Settings (`/settings`): appearance, writing, security, sync, export, this device, devices,
//! about.
//!
//! Each change shows at once and is saved with `settings.set` (device-only, never synced).
//! The open-source licenses have their own screen, `/settings/licenses`.

pub mod about;
pub mod appearance;
pub mod backup;
pub mod device;
pub mod devices;
pub mod export;
pub mod fingerprint;
pub mod folder;
pub mod licenses;
pub mod row;
pub mod security;
pub mod sync;

use leptos::prelude::{ClassAttribute, ElementChild, IntoView, component, view};

use super::PaneBody;
use crate::components::TopBar;

/// The settings screen.
#[component]
pub fn SettingsScreen() -> impl IntoView {
    view! {
        <TopBar title="Settings" back="/" />
        <PaneBody>
            <div class="wa-settings">
                <appearance::Appearance />
                <appearance::Writing />
                <security::Security />
                <sync::SyncSection />
                <export::Export />
                <device::ThisDevice />
                <devices::Devices />
                <about::About />
            </div>
        </PaneBody>
    }
}
