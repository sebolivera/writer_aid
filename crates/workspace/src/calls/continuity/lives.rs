//! Characters named in a scene dated after their death or before their birth. A character's
//! story date runs from birth (`start`) to death (`end`, when known).
//!
//! Each scene is scanned once, for only the characters its date falls outside of, with the
//! same matcher as `page.appearances` (links by id, title or alias; plain-text names).

use std::collections::BTreeSet;

use wa_api::{Finding, FindingKind};
use wa_domain::{Page, StoryDate, builtin, find_links, find_mentions};

use super::{Scan, finding, key, offset};
use crate::backlinks::{names, points_at};
use crate::calls::mentions::{plain_names, spot_excerpt};

/// A dated character and what the scan needs of them.
struct Life<'a> {
    page: &'a Page,
    date: &'a StoryDate,
    plain: Vec<String>,
    folded: BTreeSet<String>,
}

/// Every (scene, character) pair where the scene names someone not alive on its dates.
pub(super) fn outside_lives(scan: &Scan<'_>) -> Vec<Finding> {
    let lives: Vec<Life<'_>> = scan
        .state
        .pages
        .values()
        .filter(|page| page.meta.trashed.is_none())
        .filter(|page| page.meta.kind.as_str() == builtin::CHARACTER)
        .filter_map(|page| {
            Some(Life {
                page,
                date: page.meta.story_date.as_ref()?,
                plain: plain_names(page),
                folded: names(page),
            })
        })
        .collect();
    let mut found = Vec::new();
    for scene in scan.dated_scenes() {
        let Some(date) = &scene.meta.story_date else {
            continue;
        };
        let outside: Vec<(&Life<'_>, FindingKind)> = lives
            .iter()
            .filter_map(|life| Some((life, outside(date, life.date)?)))
            .collect();
        if !outside.is_empty() {
            found.extend(in_scene(scan, scene, &outside));
        }
    }
    found
}

/// Whether a scene dated `scene` falls after the death or before the birth of `life`.
fn outside(scene: &StoryDate, life: &StoryDate) -> Option<FindingKind> {
    let death = life.end.as_ref().map(|end| end.day);
    if death.is_some_and(|death| death >= life.start.day && scene.start.day > death) {
        return Some(FindingKind::AfterDeath);
    }
    (scene.last_day() < life.start.day).then_some(FindingKind::BeforeBirth)
}

/// Findings for the characters of `outside` that `scene` names, at their first spot.
fn in_scene(scan: &Scan<'_>, scene: &Page, outside: &[(&Life<'_>, FindingKind)]) -> Vec<Finding> {
    let body = scene.body.as_str();
    let mut owners = Vec::new();
    let mut plain = Vec::new();
    for (at, (life, _)) in outside.iter().enumerate() {
        owners.extend(life.plain.iter().map(|_| at));
        plain.extend(life.plain.iter().cloned());
    }
    let mut first: Vec<Option<(usize, usize)>> = vec![None; outside.len()];
    let mut note = |at: usize, span: (usize, usize)| {
        if let Some(slot) = first.get_mut(at)
            && slot.is_none_or(|kept| span.0 < kept.0)
        {
            *slot = Some(span);
        }
    };
    for link in find_links(body) {
        for (at, (life, _)) in outside.iter().enumerate() {
            if points_at(&link, life.page.id, &life.folded) {
                note(at, (link.start, link.end));
            }
        }
    }
    for mention in find_mentions(body, &plain) {
        if let Some(&at) = owners.get(mention.name) {
            note(at, (mention.start, mention.end));
        }
    }
    outside
        .iter()
        .zip(first)
        .filter_map(|((life, kind), spot)| {
            let (start, end) = spot?;
            Some(one(scan, scene, (life, *kind), (start, end)))
        })
        .collect()
}

fn one(
    scan: &Scan<'_>,
    scene: &Page,
    (life, kind): (&Life<'_>, FindingKind),
    (start, stop): (usize, usize),
) -> Finding {
    let rule = if kind == FindingKind::AfterDeath {
        "death"
    } else {
        "birth"
    };
    let mut found = finding(
        scan.state,
        kind,
        scene,
        key(rule, &[scene.id, life.page.id]),
    );
    found.at = Some(offset(start));
    found.other = Some(scan.state.summary(life.page));
    found.when = scene
        .meta
        .story_date
        .as_ref()
        .map_or_else(String::new, |date| date.name(&scan.calendar));
    let other = match (kind, &life.date.end) {
        (FindingKind::AfterDeath, Some(end)) => end,
        _ => &life.date.start,
    };
    found.other_when = other.name(&scan.calendar);
    found.excerpt = Some(spot_excerpt(scan.state, &scene.body, start, stop));
    found
}
