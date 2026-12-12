//! "Mentioned in": the pages that name this one. A wiki page lists the scenes it appears in
//! first ([`super::appearances`]), by link or plain name, then the other pages linking here.

use leptos::prelude::{
    ClassAttribute, CollectView, Effect, ElementChild, Get, GetUntracked, IntoAny, IntoView, Memo,
    RwSignal, Set, Show, Track, With, component, view,
};
use leptos::task::spawn_local;
use wa_api::{Appearance, Appearances, Backlink};
use wa_domain::{Behavior, PageId};

use super::super::session::PageState;
use super::super::text::{behavior, kind_icon, shown_title, status_class};
use super::super::{changes, saver};
use super::appearances::{SceneList, scenes_heading};
use crate::components::{Icon, ListItem};
use crate::state::{AppState, use_app};

/// Pages naming this one: on wiki pages the scenes first, then the other pages linking here.
#[component]
pub fn Mentions(
    /// The page on screen.
    state: PageState,
) -> impl IntoView {
    let app = use_app();
    let wiki = Memo::new(move |_| {
        state.view.with(|view| {
            view.as_ref()
                .is_some_and(|view| matches!(behavior(view), Behavior::Bible | Behavior::Note))
        })
    });
    let scenes = RwSignal::new(Vec::<Appearance>::new());
    follow(app, state, wiki, scenes);
    let links = Memo::new(move |_| {
        let shown: Vec<PageId> = scenes.with(|list| list.iter().map(|a| a.scene.id).collect());
        state.view.with(|view| {
            view.as_ref().map_or_else(Vec::new, |view| {
                let mut links = view.backlinks.clone();
                links.retain(|link| !shown.contains(&link.from.id));
                links
            })
        })
    });
    let heading = move || scenes.with(|list| heading(list, links.with(Vec::len)));
    let also = move || scenes.with(|list| !list.is_empty()) && links.with(|l| !l.is_empty());
    let empty = move || scenes.with(Vec::is_empty) && links.with(Vec::is_empty);
    view! {
        <section class="wa-details__section">
            <h3 class="wa-details__title">{heading}</h3>
            <Show when=empty>
                <p class="wa-details__empty">{move || hint(wiki.get())}</p>
            </Show>
            <SceneList state=state scenes=scenes />
            <Show when=also>
                <h4 class="wa-appear__also">"Also linked from"</h4>
            </Show>
            <Show when=move || links.with(|links| !links.is_empty())>
                <div class="wa-list wa-details__mentions">
                    {move || links.get().into_iter().map(mention).collect_view()}
                </div>
            </Show>
        </section>
    }
}

/// The section's title: the scenes when there are some, else the linking pages.
pub fn heading(scenes: &[Appearance], links: usize) -> String {
    if !scenes.is_empty() {
        return scenes_heading(scenes);
    }
    match links {
        0 => "Mentioned nowhere yet".to_owned(),
        1 => "Mentioned in 1 page".to_owned(),
        count => format!("Mentioned in {count} pages"),
    }
}

/// What to do when nothing mentions the page.
pub const fn hint(wiki: bool) -> &'static str {
    if wiki {
        "No scene names it yet: its title and every “Also called” name count. Type [[ in any page to link it."
    } else {
        "Type [[ in any page to link it here."
    }
}

/// Reloads the scenes when pages change, the title or aliases change, or another page opens.
fn follow(app: AppState, state: PageState, wiki: Memo<bool>, scenes: RwSignal<Vec<Appearance>>) {
    let names = Memo::new(move |_| {
        state
            .meta
            .with(|meta| (meta.title.clone(), meta.aliases.clone()))
    });
    Effect::new(move |before: Option<Option<PageId>>| {
        changes::track();
        names.track();
        let id = state.id.get().filter(|_| wiki.get());
        if before.is_some_and(|before| before != id) {
            scenes.set(Vec::new());
        }
        load(app, state, id, scenes);
        id
    });
}

fn load(app: AppState, state: PageState, id: Option<PageId>, scenes: RwSignal<Vec<Appearance>>) {
    let Some(id) = id else {
        scenes.set(Vec::new());
        return;
    };
    spawn_local(async move {
        saver::settled().await;
        if let Ok(found) = app.call(&Appearances { id }).await
            && state.id.try_get_untracked() == Some(Some(id))
            && scenes
                .try_get_untracked()
                .is_some_and(|shown| shown != found)
        {
            let _gone: Option<Vec<Appearance>> = scenes.try_set(found);
        }
    });
}

fn mention(link: Backlink) -> impl IntoView {
    let Backlink { from, context } = link;
    let status = from.status;
    let kind = from.kind.to_string();
    let leading = move || match status {
        Some(_) => view! { <span class=status_class(status)></span> }.into_any(),
        None => view! { <Icon name=kind_icon(&kind) /> }.into_any(),
    };
    view! {
        <ListItem
            headline=shown_title(&from.title)
            supporting=context
            href=format!("/page/{}", from.id)
            leading=leading
        />
    }
}
