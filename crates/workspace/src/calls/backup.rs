//! `export.backup` and `import.files`: the plain-text backup out, and back in as new pages
//! (with their reading marks).

mod marks;

use std::collections::{BTreeMap, BTreeSet};

use wa_api::saving::CONFLICT_TAG;
use wa_api::{ApiError, ExportedFiles, ImportFiles, ImportReport};
use wa_domain::{
    BackupOptions, Behavior, EXPORT_FORMAT, ExportScope, FieldValue, MANIFEST_FILE, Page, PageId,
    Rank, ReadBackup, SkippedFile, Snapshot, Timestamp, export_backup_marked, read_backup, rebind,
};

use crate::ctx::Ctx;
use crate::state::{State, fresh, invalid};
use crate::tree;

/// The backup of `scope`: page files, snapshot files and the manifest.
pub(crate) fn export(
    state: &State,
    scope: &ExportScope,
    now: Timestamp,
) -> Result<ExportedFiles, ApiError> {
    match scope {
        ExportScope::Vault => {},
        ExportScope::Subtree { root } => {
            state.live(*root)?;
        },
        ExportScope::Pages { ids } => {
            for id in ids {
                state.live(*id)?;
            }
        },
    }
    let options = BackupOptions {
        scope,
        app_version: env!("CARGO_PKG_VERSION"),
        now,
    };
    let live = marks::live(state);
    let files = export_backup_marked(&state.pages, &state.snapshots, &live, options);
    let files = files.into_iter().map(|file| (file.path, file.content));
    Ok(ExportedFiles {
        files: files.collect(),
    })
}

/// Adds what the files hold as new pages; existing pages are never changed.
pub(crate) fn import(cx: &mut Ctx<'_>, call: &ImportFiles) -> Result<ImportReport, ApiError> {
    if let Some(parent) = call.parent {
        cx.state.live(parent)?;
    }
    let mut read = read_backup(&call.files, cx.now);
    let listed = call.files.iter().any(|(path, _)| path == MANIFEST_FILE);
    check_manifest(&read, listed)?;
    let mut skipped = core::mem::take(&mut read.skipped);
    keep_own_templates(cx.state, &mut read, &mut skipped);
    let ids = new_ids(read.pages.iter().map(|page| page.page.id))?;
    let marked = marks::rebound(core::mem::take(&mut read.marks), &ids, cx.now)?;
    orphans(&mut read, &ids, &mut skipped);
    let snapshot_ids = new_ids(read.snapshots.iter().map(|read| read.snapshot.id))?;
    let (mut pages, mut snapshots) = rebind(read, &ids, &snapshot_ids);
    drop_dangling(cx.state, &mut pages, &mut snapshots);
    let first = place(cx.state, &mut pages, call.parent);
    let calendars = pages
        .iter_mut()
        .filter(|page| super::story::is_calendar(page));
    for page in calendars.filter(|page| !page.meta.tags.iter().any(|tag| tag == CONFLICT_TAG)) {
        page.meta.tags.push(CONFLICT_TAG.to_owned());
    }
    let report = ImportReport {
        pages: count(pages.len()),
        snapshots: count(snapshots.len()),
        marks: count(marked.len()),
        skipped,
        first,
    };
    write(cx, pages, snapshots)?;
    marks::write(cx, marked)?;
    Ok(report)
}

/// Refuses a backup whose manifest is missing (`listed` is false), damaged, or newer.
fn check_manifest(read: &ReadBackup, listed: bool) -> Result<(), ApiError> {
    match (read.format, &read.manifest) {
        (Some(format), _) if format > EXPORT_FORMAT => Err(invalid(
            "this export was made by a newer Writer Aid: update the app first",
        )),
        (_, Some(_)) => Ok(()),
        (_, None) if !listed => Err(invalid(
            "this folder has no manifest (writer-aid-export.json), so it is not a Writer Aid backup \
             this app can read: nothing was imported",
        )),
        (_, None) => Err(invalid(
            "the backup's manifest (writer-aid-export.json) is damaged: nothing was imported",
        )),
    }
}

/// Leaves out template pages for a kind the vault already defines with a live template, and
/// all but the first file (by path) of templates for one kind.
fn keep_own_templates(state: &State, read: &mut ReadBackup, skipped: &mut Vec<SkippedFile>) {
    let mut seen = BTreeSet::new();
    read.pages.retain(|page| {
        let Some(spec) = &page.page.meta.template else {
            return true;
        };
        let held = state.template(&spec.kind);
        let reason = if held.is_some_and(|template| template.meta.trashed.is_none()) {
            "the vault already has a template for this kind"
        } else if !seen.insert(spec.kind.clone()) {
            "the backup has another template for this kind"
        } else {
            return true;
        };
        skipped.push(SkippedFile {
            file: page.file.clone(),
            reason: reason.to_owned(),
        });
        false
    });
}

/// Leaves out snapshots whose page is not imported.
fn orphans(read: &mut ReadBackup, ids: &BTreeMap<PageId, PageId>, skipped: &mut Vec<SkippedFile>) {
    read.snapshots.retain(|snapshot| {
        let kept = ids.contains_key(&snapshot.snapshot.page);
        if !kept {
            skipped.push(SkippedFile {
                file: snapshot.file.clone(),
                reason: "its page is not imported".to_owned(),
            });
        }
        kept
    });
}

/// Drops sheet links to pages that are neither imported nor in the vault.
fn drop_dangling(state: &State, pages: &mut [Page], snapshots: &mut [Snapshot]) {
    let known: BTreeSet<PageId> = pages
        .iter()
        .map(|page| page.id)
        .chain(state.pages.keys().copied())
        .collect();
    let metas = pages.iter_mut().map(|page| &mut page.meta);
    let metas = metas.chain(snapshots.iter_mut().map(|snapshot| &mut snapshot.meta));
    for meta in metas {
        meta.fields.retain(|_, value| match value {
            FieldValue::Link(id) => known.contains(id),
            FieldValue::Links(ids) => {
                ids.retain(|id| known.contains(id));
                true
            },
            FieldValue::Text(_) | FieldValue::Number(_) | FieldValue::Choice(_) => true,
        });
    }
}

/// A fresh random id for each old one, in the same order, so ties broken by id stay as they were.
fn new_ids<K>(
    old: impl Iterator<Item = wa_domain::Id<K>>,
) -> Result<BTreeMap<wa_domain::Id<K>, wa_domain::Id<K>>, ApiError> {
    let old: BTreeSet<wa_domain::Id<K>> = old.collect();
    let new = old
        .iter()
        .map(|_| fresh())
        .collect::<Result<BTreeSet<_>, _>>()?;
    if new.len() != old.len() {
        return Err(invalid("two new ids were the same; try again"));
    }
    Ok(old.into_iter().zip(new).collect())
}

/// Puts the top pages (no parent among the imported ones) under `parent` (manuscript pages)
/// or at the top level, after what is there; they keep their ranks where nothing is.
/// Answers the first of them.
fn place(state: &State, pages: &mut [Page], parent: Option<PageId>) -> Option<PageId> {
    let templates: BTreeMap<_, Behavior> = pages
        .iter()
        .filter_map(|page| page.meta.template.as_ref())
        .map(|spec| (spec.kind.clone(), spec.behavior))
        .collect();
    let mut tops: Vec<&mut Page> = pages
        .iter_mut()
        .filter(|p| p.meta.parent.is_none())
        .collect();
    tops.sort_by(|a, b| a.meta.rank.cmp(&b.meta.rank));
    let first = tops.first().map(|page| page.id);
    let mut groups: BTreeMap<Option<PageId>, Vec<&mut Page>> = BTreeMap::new();
    for page in tops {
        let behavior = templates.get(&page.meta.kind).copied();
        let behavior = behavior.unwrap_or_else(|| state.behavior(&page.meta.kind));
        let manuscript = page.meta.template.is_none() && behavior == Behavior::Manuscript;
        let target = parent.filter(|_| manuscript);
        groups.entry(target).or_default().push(page);
    }
    for (target, group) in groups {
        let here = tree::siblings(state, target, None);
        let ranks: BTreeSet<&Rank> = group.iter().map(|page| &page.meta.rank).collect();
        if here.is_empty() && ranks.len() == group.len() {
            for page in group {
                page.meta.parent = target;
            }
            continue;
        }
        let mut last = here.last().map(|page| page.meta.rank.clone());
        for page in group {
            let rank = Rank::between(last.as_ref(), None);
            page.meta.parent = target;
            page.meta.rank = rank.clone();
            last = Some(rank);
        }
    }
    first
}

/// Writes parents before children, then snapshots; each page is one whole write.
fn write(cx: &mut Ctx<'_>, mut pages: Vec<Page>, snapshots: Vec<Snapshot>) -> Result<(), ApiError> {
    let parents: BTreeMap<PageId, Option<PageId>> = pages
        .iter()
        .map(|page| (page.id, page.meta.parent))
        .collect();
    let depth = |page: &Page| {
        let mut steps = 0_usize;
        let mut next = page.meta.parent;
        while let Some(id) = next.filter(|_| steps <= parents.len()) {
            steps += 1;
            next = parents.get(&id).copied().flatten();
        }
        steps
    };
    pages.sort_by_cached_key(|page| depth(page));
    for page in pages {
        cx.put_page(page)?;
    }
    for snapshot in snapshots {
        cx.put_snapshot(snapshot)?;
    }
    Ok(())
}

fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}
