//! Writer Aid user interface.
//!
//! Leptos (client-side rendering) compiled to WebAssembly and served by Trunk, talking to
//! the Tauri app or, with feature `demo`, to an in-browser demo backend.
//! Read `AGENTS.md` next to this crate before changing anything.
#![expect(
    clippy::same_name_method,
    clippy::empty_enums,
    reason = "Leptos #[component] derives typed-builder props: an inherent `builder()` next to \
              `Props::builder()`, and empty enums that name missing required props"
)]

pub mod app;
pub mod backend;
pub mod clock;
pub mod components;
pub mod layout;
pub mod platform;
pub mod screens;
pub mod shared;
pub mod start;
pub mod state;
pub mod theme;

#[cfg(target_arch = "wasm32")]
use getrandom as _;

fn main() {
    console_error_panic_hook::set_once();
    leptos::mount::mount_to_body(app::App);
}
