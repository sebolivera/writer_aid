//! A wiki page's appearances: the scenes naming it, in binder order, each with its spots.
//!
//! Shown inside the "Mentioned" section ([`super::mentions`]). A plain mention offers "Link" (that spot) and the scene "Link all"; both save the scene
//! through `mentions.link` and offer Undo, which saves the text before as a normal save.

use leptos::prelude::{
    AddAnyAttr, Callback, ClassAttribute, CollectView, ElementChild, Get, GetUntracked,
    GlobalAttributes, IntoAny, IntoView, RwSignal, Set, Show, With, component, view,
};
use leptos::task::spawn_local;
use wa_api::{ApiError, Appearance, LinkMentions, Linked, SaveBody, Spot};
use wa_domain::PageId;

use super::super::session::PageState;
use super::super::text::shown_title;
use super::super::{changes, saver};
use crate::components::{Button, ButtonStyle, Icon};
use crate::screens::search::kit::{page_at, page_href};
use crate::state::{AppState, use_app};

/// Spots shown per scene before "Show more".
const FEW: usize = 3;

/// The scenes naming a wiki page, each with its spots; nothing when there are none.
#[component]
pub fn SceneList(
    /// The wiki page on screen.
    state: PageState,
    /// Its appearances, loaded by the caller.
    scenes: RwSignal<Vec<Appearance>>,
) -> impl IntoView {
    let app = use_app();
    let rows = move || {
        scenes
            .get()
            .into_iter()
            .map(|found| view! { <Scene app=app state=state found=found /> })
            .collect_view()
    };
    view! {
        <Show when=move || scenes.with(|list| !list.is_empty())>
            <div class="wa-appear">{rows}</div>
        </Show>
    }
}

/// "Appears in 3 scenes · 2 unlinked".
pub fn scenes_heading(list: &[Appearance]) -> String {
    let unlinked: u32 = list.iter().map(|found| found.unlinked).sum();
    let scenes = match list.len() {
        0 => return "Appears in no scene yet".to_owned(),
        1 => "Appears in 1 scene".to_owned(),
        count => format!("Appears in {count} scenes"),
    };
    match unlinked {
        0 => scenes,
        count => format!("{scenes} · {count} unlinked"),
    }
}

/// "5 mentions · 2 unlinked".
pub fn tally(found: &Appearance) -> String {
    let total = found.linked.saturating_add(found.unlinked);
    let mentions = if total == 1 {
        "1 mention".to_owned()
    } else {
        format!("{total} mentions")
    };
    match found.unlinked {
        0 => mentions,
        count => format!("{mentions} · {count} unlinked"),
    }
}

#[component]
fn Scene(app: AppState, state: PageState, found: Appearance) -> impl IntoView {
    let scene = found.scene.id;
    let more = RwSignal::new(false);
    let extra = found.spots.len().saturating_sub(FEW);
    let spots = found.spots.clone();
    let shown = move || {
        let count = if more.get() { spots.len() } else { FEW };
        spots
            .iter()
            .take(count)
            .cloned()
            .map(|spot| spot_row(app, state, scene, spot))
            .collect_view()
    };
    view! {
        <div class="wa-appear__scene">
            <div class="wa-appear__head">
                <a class="wa-appear__title" href=page_href(scene)>
                    <span class="wa-appear__name">{shown_title(&found.scene.title)}</span>
                    <span class="wa-appear__count">{tally(&found)}</span>
                </a>
                {(found.unlinked > 0).then(|| view! {
                    <Button variant=ButtonStyle::Text icon="add_link" on:click=move |_| link(app, state, scene, None)>
                        "Link all"
                    </Button>
                })}
            </div>
            <div class="wa-appear__spots">{shown}</div>
            <Show when=move || (extra > 0) && !more.get()>
                <Button variant=ButtonStyle::Text class="wa-appear__more" on:click=move |_| more.set(true)>
                    {format!("Show {extra} more")}
                </Button>
            </Show>
        </div>
    }
}

fn spot_row(app: AppState, state: PageState, scene: PageId, spot: Spot) -> impl IntoView {
    let Spot {
        at,
        linked,
        excerpt,
    } = spot;
    let action = if linked {
        view! { <span class="wa-appear__linked" title="Linked"><Icon name="link" /></span> }
            .into_any()
    } else {
        view! {
            <Button variant=ButtonStyle::Text class="wa-appear__link" on:click=move |_| link(app, state, scene, Some(at))>
                "Link"
            </Button>
        }
        .into_any()
    };
    let class = if linked {
        "wa-appear__spot"
    } else {
        "wa-appear__spot wa-appear__spot--plain"
    };
    view! {
        <div class=class>
            <a class="wa-appear__text" href=page_at(scene, at)>
                {excerpt.before}<mark class="wa-hit">{excerpt.found}</mark>{excerpt.after}
            </a>
            {action}
        </div>
    }
}

/// Links the mention at `at` (or every one) of the page on screen in `scene`.
fn link(app: AppState, state: PageState, scene: PageId, at: Option<u32>) {
    let Some(target) = state.id.get_untracked() else {
        return;
    };
    if saver::unsaved(scene) {
        app.toasts
            .show("That scene has changes waiting to be saved. Try again in a moment.");
        return;
    }
    spawn_local(async move {
        match app.call(&LinkMentions { scene, target, at }).await {
            Ok(linked) => {
                changes::bump();
                let text = match linked.count {
                    1 => "Linked".to_owned(),
                    count => format!("Linked {count} mentions"),
                };
                let undo = Callback::new(move |()| undo(app, scene, &linked));
                app.toasts.with_action(text, "Undo", undo);
            },
            Err(ApiError::NotFound) => {
                app.toasts
                    .show("That scene changed since. The list is up to date now.");
                changes::bump();
            },
            Err(error) => app.toasts.error(&error),
        }
    });
}

/// Puts the scene's text back as it was before the links, with a normal save.
fn undo(app: AppState, scene: PageId, linked: &Linked) {
    let call = SaveBody {
        id: scene,
        body: linked.before.clone(),
        base: linked.after.clone(),
    };
    spawn_local(async move {
        match app.call(&call).await {
            Ok(_saved) => changes::bump(),
            Err(error) => app.toasts.error(&error),
        }
    });
}

#[cfg(test)]
mod tests;
