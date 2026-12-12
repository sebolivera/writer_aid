//! The desk (`/`), where a session starts and ends.
//!
//! A greeting, what happens next, the week so far, the inbox and loose ends, recent pages
//! and "Stop for today". The top bar keeps the phone's way to the inbox, the settings and
//! Lock. `/?sync` opens the sync panel.

pub mod bridge;
pub mod cards;
pub mod greeting;
pub mod recent;
pub mod stop;
pub mod sync;
pub mod week;

use leptos::prelude::{
    AddAnyAttr, ClassAttribute, ElementChild, GetUntracked, IntoView, RwSignal, Set, component,
    view,
};
use leptos::task::spawn_local;
use leptos_router::hooks::use_location;
use wa_api::{
    ApiError, Binder, Call, GetBridge, ListInbox, LooseEndRow, LooseEnds, PageSummary, TreeNode,
    WeekStats, Wiki,
};
use wa_domain::{Behavior, BridgeNote, LastOpen, WeekSummary};

use super::PaneBody;
use super::search::kit::raw_param;
use crate::clock;
use crate::components::{Button, ButtonStyle, IconButton, Menu, MenuItem, TopBar};
use crate::state::{AppState, use_app};

/// The answer of `bridge.get`: the newest note and the last open page.
pub type BridgeReply = (Option<BridgeNote>, Option<LastOpen>);

/// Everything the desk loads when it opens; each part is `None` until it arrives.
#[derive(Clone, Copy, Debug)]
pub struct DeskData {
    /// The newest bridge note and last open page.
    pub bridge: RwSignal<Option<BridgeReply>>,
    /// This week's words.
    pub week: RwSignal<Option<WeekSummary>>,
    /// Captures waiting, newest first.
    pub inbox: RwSignal<Option<Vec<PageSummary>>>,
    /// Every TK and comment.
    pub loose: RwSignal<Option<Vec<LooseEndRow>>>,
    /// Manuscript pages in binder order.
    pub manuscript: RwSignal<Option<Vec<PageSummary>>>,
    /// Story-bible and note pages.
    pub others: RwSignal<Option<Vec<PageSummary>>>,
}

impl DeskData {
    /// Starts loading every part.
    pub fn load(app: AppState) -> Self {
        let data = Self {
            bridge: RwSignal::new(None),
            week: RwSignal::new(None),
            inbox: RwSignal::new(None),
            loose: RwSignal::new(None),
            manuscript: RwSignal::new(None),
            others: RwSignal::new(None),
        };
        let utc_offset_minutes = clock::utc_offset_minutes();
        load(app, GetBridge, data.bridge, |reply| reply);
        load(app, WeekStats { utc_offset_minutes }, data.week, |reply| {
            reply
        });
        load(app, ListInbox, data.inbox, |reply| reply);
        load(app, LooseEnds, data.loose, |reply| reply);
        load(app, Binder, data.manuscript, |tree| {
            let mut pages = Vec::new();
            flatten(tree, &mut pages);
            pages
        });
        load(app, Wiki, data.others, |groups| {
            groups
                .into_iter()
                .filter(|group| matches!(group.behavior, Behavior::Bible | Behavior::Note))
                .flat_map(|group| group.pages)
                .collect()
        });
        data
    }
}

/// Sends `call` and stores its reply, reshaped, in `into`. A locked vault is left to the
/// session guard; other errors show a toast.
fn load<C, T>(app: AppState, call: C, into: RwSignal<Option<T>>, shape: fn(C::Reply) -> T)
where
    C: Call + 'static,
    C::Reply: 'static,
    T: Send + Sync + 'static,
{
    spawn_local(async move {
        match app.call(&call).await {
            Ok(reply) => into.set(Some(shape(reply))),
            Err(ApiError::Locked) => {},
            Err(error) => app.toasts.error(&error),
        }
    });
}

/// The binder's pages, depth first.
fn flatten(nodes: Vec<TreeNode>, out: &mut Vec<PageSummary>) {
    for node in nodes {
        out.push(node.page);
        flatten(node.children, out);
    }
}

/// The desk screen.
#[component]
pub fn Desk() -> impl IntoView {
    let app = use_app();
    let data = DeskData::load(app);
    let stopping = RwSignal::new(false);
    let address = use_location().search.get_untracked();
    let syncing = RwSignal::new(raw_param(&address, "sync").is_some());
    view! {
        <TopBar title="Desk">
            <IconButton icon="format_list_bulleted" label="Revision queue" href="/marks" />
            <IconButton icon="inbox" label="Inbox" href="/inbox" class="wa-compact-only" />
            <Menu label="More">
                <MenuItem icon="bookmark" label="Stop for today" on:click=move |_| stopping.set(true) />
                <MenuItem icon="sync" label="Sync and conflicts" on:click=move |_| syncing.set(true) />
                <MenuItem icon="check" label="Continuity" href="/continuity" />
                <MenuItem icon="settings" label="Settings" href="/settings" />
                <MenuItem icon="lock" label="Lock now" on:click=move |_| app.lock_now() />
            </Menu>
        </TopBar>
        <PaneBody>
            <div class="wa-desk">
                <greeting::Greeting sync=syncing />
                <bridge::BridgeCard data=data />
                <div class="wa-desk__grid">
                    <week::WeekCard week=data.week />
                    <cards::InboxCard captures=data.inbox />
                    <cards::LooseCard rows=data.loose />
                    <sync::ConflictsCard open=syncing />
                </div>
                <recent::RecentPages data=data />
                <div class="wa-desk__end">
                    <p class="wa-desk__end-text">"Done for now? Leave yourself a note for next time."</p>
                    <Button variant=ButtonStyle::Outlined icon="bookmark" on:click=move |_| stopping.set(true)>
                        "Stop for today"
                    </Button>
                </div>
            </div>
        </PaneBody>
        <stop::StopDialog open=stopping data=data />
        <sync::SyncDialog open=syncing />
    }
}
