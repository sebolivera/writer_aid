//! `names.harvest`: capitalised names that come back across the manuscript and have no page.

use wa_api::{HarvestNames, NameCandidate, NameExample};
use wa_domain::{Found, Page, harvest_names};

use crate::calls::mentions::{plain_names, spot_excerpt};
use crate::state::State;
use crate::tree;

/// Names seen at least `min` times in the manuscript's text, most frequent first, that are
/// not the title or alias of a page outside the trash.
pub(crate) fn harvest(state: &State, call: &HarvestNames) -> Vec<NameCandidate> {
    let mut order = Vec::new();
    tree::flatten(&tree::binder(state), &mut order);
    let scenes: Vec<&Page> = order.iter().filter_map(|id| state.pages.get(id)).collect();
    let bodies: Vec<&str> = scenes.iter().map(|page| page.body.as_str()).collect();
    let known: Vec<String> = state
        .pages
        .values()
        .filter(|page| page.meta.trashed.is_none())
        .flat_map(plain_names)
        .collect();
    harvest_names(&bodies, &known, call.min.max(1))
        .into_iter()
        .take(HarvestNames::LIMIT)
        .map(|name| NameCandidate {
            name: name.name,
            count: name.count,
            scenes: name.bodies,
            examples: name
                .examples
                .iter()
                .filter_map(|found| example(state, &scenes, found))
                .collect(),
        })
        .collect()
}

fn example(state: &State, scenes: &[&Page], found: &Found) -> Option<NameExample> {
    let scene = scenes.get(found.body)?;
    Some(NameExample {
        scene: scene.id,
        title: scene.meta.title.clone(),
        at: u32::try_from(found.start).unwrap_or(u32::MAX),
        excerpt: spot_excerpt(state, &scene.body, found.start, found.end),
    })
}
