//! The typed client for backend calls: the Tauri app, or the in-browser demo (feature `demo`).
//!
//! Both hosts offer the same few functions (`send`, `open_url`, `pick_folder`); this file picks
//! one at compile time, so screens never check which build they run in.

#[cfg(feature = "demo")]
pub mod demo;
#[cfg(not(feature = "demo"))]
pub mod tauri;

#[cfg(feature = "demo")]
use self::demo as host;
#[cfg(not(feature = "demo"))]
use self::tauri as host;

use core::pin::Pin;

pub use host::{has_folder_picker, open_url as open_external, pick_folder};
use wa_api::{ApiError, Call, Request};

/// A boxed future for the browser's single thread.
///
/// Functions return this instead of being `async fn`: clippy's `future_not_send` rejects
/// opaque futures that hold JS values, and a boxed future is `'static` for `spawn_local`.
pub type LocalFuture<T> = Pin<Box<dyn Future<Output = T>>>;

/// What a reply that does not match its call reports (never the reply itself).
const BAD_REPLY: &str = "the reply had an unexpected shape";

/// Sends `call` to whatever answers it in this build (the Tauri app or the demo) and
/// decodes the reply. Screens use [`crate::state::AppState::call`], which also reacts to
/// [`ApiError::Locked`].
pub fn call<C>(call: &C) -> LocalFuture<Result<C::Reply, ApiError>>
where
    C: Call,
    C::Reply: 'static,
{
    let sent = Request::new(call).map(|request| host::send(&request));
    Box::pin(async move {
        let reply = sent?.await?;
        serde_json::from_value(reply).map_err(|_err| ApiError::Invalid(BAD_REPLY.to_owned()))
    })
}
