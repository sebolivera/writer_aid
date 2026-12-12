//! `wiki.list`: story-bible, note and template kinds with their pages.

use std::collections::BTreeMap;

use wa_api::KindGroup;
use wa_domain::{Behavior, KindKey, Page, Rank, builtin, is_hidden_kind};

use crate::state::State;
use crate::text::{fold, title_key};

/// Groups sort by behavior, then by their template's rank (kinds without one last), then label.
type GroupKey = (Behavior, bool, Option<Rank>, String);

/// One group per bible, note or template kind, empty kinds included; captures excluded.
pub(crate) fn wiki(state: &State) -> Vec<KindGroup> {
    let mut kinds: BTreeMap<KindKey, Vec<&Page>> = state
        .derived
        .template_kinds()
        .map(|kind| (kind.clone(), Vec::new()))
        .collect();
    for page in state
        .pages
        .values()
        .filter(|page| page.meta.trashed.is_none() && page.meta.kind.as_str() != builtin::CALENDAR)
        .filter(|page| !is_hidden_kind(&page.meta.kind))
    {
        kinds.entry(page.meta.kind.clone()).or_default().push(page);
    }
    let mut groups: Vec<(GroupKey, KindGroup)> = kinds
        .into_iter()
        .filter_map(|(kind, pages)| group(state, kind, pages))
        .collect();
    groups.sort_by(|a, b| a.0.cmp(&b.0));
    groups.into_iter().map(|(_, group)| group).collect()
}

fn group(state: &State, kind: KindKey, mut pages: Vec<&Page>) -> Option<(GroupKey, KindGroup)> {
    let behavior = state.behavior(&kind);
    if !matches!(
        behavior,
        Behavior::Bible | Behavior::Note | Behavior::Template
    ) {
        return None;
    }
    let template = state.template(&kind);
    let label = template.map_or_else(|| fallback_label(&kind), |page| page.meta.title.clone());
    let icon = state
        .spec(&kind)
        .map_or_else(|| fallback_icon(&kind), |spec| spec.icon.clone());
    let rank = template.map(|page| page.meta.rank.clone());
    pages.sort_by_cached_key(|page| title_key(page));
    let key = (behavior, rank.is_none(), rank, fold(&label));
    let group = KindGroup {
        kind,
        label,
        icon,
        behavior,
        pages: pages.into_iter().map(|page| state.summary(page)).collect(),
    };
    Some((key, group))
}

/// Label of a kind no template defines; template pages have no template of their own.
fn fallback_label(kind: &KindKey) -> String {
    if kind.as_str() == builtin::TEMPLATE {
        "Templates".to_owned()
    } else {
        kind.to_string()
    }
}

fn fallback_icon(kind: &KindKey) -> String {
    if kind.as_str() == builtin::TEMPLATE {
        "dashboard_customize".to_owned()
    } else {
        String::new()
    }
}
