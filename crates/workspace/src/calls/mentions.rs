//! `page.appearances` and `mentions.link`: where a page is named in the manuscript, and
//! turning its plain mentions into links.

use std::collections::BTreeSet;

use wa_api::{ApiError, Appearance, Appearances, Excerpt, LinkMentions, Linked, SaveBody, Spot};
use wa_domain::{Page, PageId, find_links, find_mentions, link_spans, strip_comments};

use crate::backlinks::{names, points_at, shown};
use crate::calls::pages;
use crate::ctx::Ctx;
use crate::state::{State, invalid};
use crate::tree;

/// Characters of context kept before a spot, so the name shows in two short lines.
const BEFORE: usize = 36;

/// Manuscript pages naming page `id`, in binder order, by link or by title or alias.
pub(crate) fn appearances(state: &State, id: PageId) -> Result<Vec<Appearance>, ApiError> {
    let target = state.live(id)?;
    let plain = plain_names(target);
    let folded = names(target);
    let mut order = Vec::new();
    tree::flatten(&tree::binder(state), &mut order);
    Ok(order
        .into_iter()
        .filter(|scene| *scene != id)
        .filter_map(|scene| state.pages.get(&scene))
        .filter_map(|scene| appearance(state, scene, id, &plain, &folded))
        .collect())
}

/// How `scene` names the target, if it does.
fn appearance(
    state: &State,
    scene: &Page,
    target: PageId,
    plain: &[String],
    folded: &BTreeSet<String>,
) -> Option<Appearance> {
    let body = scene.body.as_str();
    let mut spots: Vec<(usize, usize, bool)> = find_links(body)
        .into_iter()
        .filter(|link| points_at(link, target, folded))
        .map(|link| (link.start, link.end, true))
        .collect();
    let linked = spots.len();
    spots.extend(
        find_mentions(body, plain)
            .into_iter()
            .map(|mention| (mention.start, mention.end, false)),
    );
    if spots.is_empty() {
        return None;
    }
    let unlinked = spots.len() - linked;
    spots.sort_unstable();
    Some(Appearance {
        scene: state.summary(scene),
        linked: count(linked),
        unlinked: count(unlinked),
        spots: spots
            .into_iter()
            .take(Appearances::SPOTS)
            .map(|(start, end, is_link)| Spot {
                at: offset(start),
                linked: is_link,
                excerpt: spot_excerpt(state, body, start, end),
            })
            .collect(),
    })
}

/// Links one plain mention of the target (or all of them) through the normal text save.
pub(crate) fn link(cx: &mut Ctx<'_>, call: &LinkMentions) -> Result<Linked, ApiError> {
    if call.scene == call.target {
        return Err(invalid("a page does not link to itself"));
    }
    let target = cx.state.live(call.target)?;
    let plain = plain_names(target);
    let scene = cx.state.live(call.scene)?;
    let spans: Vec<(usize, usize)> = find_mentions(&scene.body, &plain)
        .into_iter()
        .filter(|mention| call.at.is_none_or(|at| offset(mention.start) == at))
        .map(|mention| (mention.start, mention.end))
        .collect();
    if spans.is_empty() {
        return Err(ApiError::NotFound);
    }
    let before = scene.body.clone();
    let after = link_spans(&before, &spans, call.target);
    let save = SaveBody {
        id: call.scene,
        body: after.clone(),
        base: before.clone(),
    };
    let saved = pages::save_body(cx, save)?;
    Ok(Linked {
        count: count(spans.len()),
        before,
        after,
        saved,
    })
}

/// The line around `start..end`, comments taken out of the whole text before any cut (so
/// half a comment never shows), with little before the spot so it stays in view.
pub(crate) fn spot_excerpt(state: &State, body: &str, start: usize, end: usize) -> Excerpt {
    let earlier = uncommented(body.get(..start).unwrap_or_default());
    let later = uncommented(body.get(end..).unwrap_or_default());
    let line_start = earlier.rfind('\n').map_or(0, |at| at + 1);
    let line_end = later.find('\n').unwrap_or(later.len());
    let parts = [
        earlier.get(line_start..).unwrap_or_default(),
        body.get(start..end).unwrap_or_default(),
        later.get(..line_end).unwrap_or_default(),
    ];
    shown(state, parts, BEFORE)
}

/// `text` without comments, and without the double spaces they leave.
fn uncommented(text: &str) -> String {
    let mut kept = strip_comments(text);
    while kept.contains("  ") {
        kept = kept.replace("  ", " ");
    }
    kept
}

/// The title and aliases of `page` as written, blanks left out.
pub(crate) fn plain_names(page: &Page) -> Vec<String> {
    core::iter::once(&page.meta.title)
        .chain(&page.meta.aliases)
        .map(|name| name.trim().to_owned())
        .filter(|name| !name.is_empty())
        .collect()
}

fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

fn offset(at: usize) -> u32 {
    u32::try_from(at).unwrap_or(u32::MAX)
}
