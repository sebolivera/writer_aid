//! Settings (`/settings`): appearance, writing, spelling, security, sync, export, this device,
//! devices, about.
//!
//! Each change shows at once and is saved with `settings.set` (device-only, never synced).
//! The open-source licenses have their own screen, `/settings/licenses`.
//! `?section=<id>` scrolls to that section once shown (for screenshots and links).

pub mod about;
pub mod appearance;
pub mod backup;
pub mod device;
pub mod devices;
pub mod export;
pub mod fingerprint;
pub mod folder;
pub mod forget;
pub mod licenses;
pub mod passphrase;
pub mod rekey;
pub mod rekey_lock;
pub mod rekey_words;
pub mod row;
pub mod security;
pub mod spelling;
pub mod sync;
pub mod writing;

use leptos::prelude::{
    ClassAttribute, ElementChild, IntoView, component, document, request_animation_frame, view,
};

use super::PaneBody;
use crate::components::TopBar;
use crate::start;

/// The settings screen.
#[component]
pub fn SettingsScreen() -> impl IntoView {
    let search = start::search();
    if let Some((_, id)) = start::pairs(&search).find(|(key, _)| *key == "section") {
        let id = id.to_owned();
        request_animation_frame(move || {
            if let Some(section) = document().get_element_by_id(&id) {
                section.scroll_into_view();
            }
        });
    }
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
                <devices::Devices />
                <about::About />
            </div>
        </PaneBody>
    }
}
