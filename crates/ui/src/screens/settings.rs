//! Settings (`/settings`): appearance, writing, spelling, security, sync, export, this device, about.
//!
//! Each change shows at once and is saved with `settings.set` (device-only, never synced).
//! The open-source licenses have their own screen, `/settings/licenses`.

pub mod about;
pub mod appearance;
pub mod backup;
pub mod device;
pub mod export;
pub mod folder;
pub mod licenses;
pub mod row;
pub mod security;
pub mod spelling;
pub mod sync;
pub mod writing;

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
                <writing::Writing />
                <spelling::SpellingSection />
                <security::Security />
                <sync::SyncSection />
                <export::Export />
                <device::ThisDevice />
                <about::About />
            </div>
        </PaneBody>
    }
}
