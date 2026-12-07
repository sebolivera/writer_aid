//! Open-source licenses (`/settings/licenses`): the notices every build bundles as
//! `third-party-licenses.txt` (written by `cargo xtask licenses`, Trunk's pre-build hook).

use leptos::either::EitherOf3;
use leptos::prelude::{
    ClassAttribute, ElementChild, IntoView, RwSignal, Set, With, component, view,
};
use leptos::task::spawn_local;
use wasm_bindgen::JsCast as _;
use wasm_bindgen_futures::JsFuture;

use crate::backend::LocalFuture;
use crate::components::{EmptyState, TopBar};
use crate::screens::PaneBody;

/// The bundled file, at the root of the UI.
const FILE: &str = "/third-party-licenses.txt";

/// The licenses screen: the whole text, to scroll through.
#[component]
pub fn LicensesScreen() -> impl IntoView {
    let text = RwSignal::new(None::<Option<String>>);
    spawn_local(async move { text.set(Some(fetch_text().await)) });
    let body = move || {
        text.with(|loaded| match loaded {
            None => EitherOf3::A(view! { <p class="wa-licenses__note">"Loading the notices…"</p> }),
            Some(Some(notices)) => {
                EitherOf3::B(view! { <pre class="wa-licenses__text">{notices.clone()}</pre> })
            },
            Some(None) => EitherOf3::C(view! {
                <EmptyState
                    icon="article"
                    title="No notices in this build"
                    body="Run cargo xtask licenses, then build again."
                />
            }),
        })
    };
    view! {
        <TopBar title="Open-source licenses" back="/settings" />
        <PaneBody>
            <div class="wa-licenses">{body}</div>
        </PaneBody>
    }
}

/// The file's text, or `None` when the build has none (a server may answer with the app).
fn fetch_text() -> LocalFuture<Option<String>> {
    Box::pin(async move {
        let window = web_sys::window()?;
        let reply = JsFuture::from(window.fetch_with_str(FILE)).await.ok()?;
        let response = reply.dyn_into::<web_sys::Response>().ok()?;
        let html = response
            .headers()
            .get("content-type")
            .ok()
            .flatten()
            .is_some_and(|kind| kind.contains("html"));
        if !response.ok() || html {
            return None;
        }
        JsFuture::from(response.text().ok()?)
            .await
            .ok()?
            .as_string()
    })
}
