//! Export fixtures (`export-*`): plain-text backups written by a release, with made-up text.
//! Every release must import each of them into a new vault, whole. Add one with
//! `WA_NEW_GOLDEN=export-1-b cargo test -p wa-app --lib golden::export::add -- --ignored`,
//! then pin it in `RELEASED` (ADR 0015).

use std::collections::BTreeSet;
use std::fmt::Write as _;

use wa_api::{
    AddMark, AllTitles, Binder, ExportToFolder, GetPage, ImportFromFolder, SetMarkDone,
    TakeSnapshot,
};
use wa_domain::{ExportManifest, ExportScope, LinkTarget, MANIFEST_FILE, MarkKind, find_links};
use wa_vault::fsx;

use super::{fixtures, hashes, manifest, root};
use crate::fence::Fence;
use crate::tests::Device;

/// The only reason an import of an export fixture into a new vault may skip a file.
const TEMPLATE_KEPT: &str = "the vault already has a template for this kind";

/// The export fixtures.
pub(super) fn exports() -> Vec<String> {
    let names = fixtures().into_iter();
    names.filter(|name| name.starts_with("export-")).collect()
}

#[test]
fn every_export_fixture_imports_whole_into_a_new_vault() {
    assert!(!exports().is_empty(), "there are export fixtures");
    for name in exports() {
        let folder = root().join(&name);
        let (device, _words) = Device::created();
        let before = device.ask(&AllTitles).unwrap().len();
        let path = folder.to_str().unwrap().to_owned();
        let report = device
            .ask(&ImportFromFolder { path, parent: None })
            .unwrap();
        let text = std::fs::read_to_string(folder.join(MANIFEST_FILE)).unwrap();
        let written: ExportManifest = serde_json::from_str(&text).unwrap();
        let reasons: BTreeSet<&str> = report.skipped.iter().map(|s| s.reason.as_str()).collect();
        assert!(
            reasons.iter().all(|r| *r == TEMPLATE_KEPT),
            "{name}: {reasons:?}"
        );
        let pages = report.pages + u32::try_from(report.skipped.len()).unwrap();
        assert_eq!(pages, written.pages, "{name}: every page file");
        assert_eq!(
            report.snapshots, written.snapshots,
            "{name}: every snapshot"
        );
        assert_eq!(
            report.marks,
            written.marks.unwrap_or(0),
            "{name}: every mark"
        );
        let after = device.ask(&AllTitles).unwrap().len();
        assert_eq!(
            after - before,
            usize::try_from(report.pages).unwrap(),
            "{name}: added"
        );
        let first = device
            .ask(&GetPage {
                id: report.first.unwrap(),
            })
            .unwrap();
        assert!(
            !first.page.meta.title.is_empty(),
            "{name}: the first page opens"
        );
        device.ask(&Binder).unwrap();
        assert_links_resolve(&device, &name);
    }
}

/// Marks the first words of the first two pages with text: an open Fix, a done Cut.
fn add_marks(device: &Device) {
    let titles = device.ask(&AllTitles).unwrap();
    let bodies = titles.iter().filter_map(|title| {
        let page = device.ask(&GetPage { id: title.id }).unwrap().page;
        let end = page.body.char_indices().nth(12)?.0;
        Some((page.id, u32::try_from(end).ok()?))
    });
    let picked: Vec<_> = bodies.take(2).collect();
    assert_eq!(picked.len(), 2, "two pages with text");
    for (number, (page, end)) in picked.into_iter().enumerate() {
        let (kind, note) = if number == 0 {
            (MarkKind::Fix, "Tighter.")
        } else {
            (MarkKind::Cut, "")
        };
        let call = AddMark {
            page,
            from: 0,
            to: end,
            kind,
            note: note.to_owned(),
        };
        let id = device.ask(&call).unwrap();
        if kind == MarkKind::Cut {
            device.ask(&SetMarkDone { id, done: true }).unwrap();
        }
    }
}

/// Every id link in the vault points at a page it holds.
fn assert_links_resolve(device: &Device, name: &str) {
    let ids: BTreeSet<_> = device
        .ask(&AllTitles)
        .unwrap()
        .into_iter()
        .map(|t| t.id)
        .collect();
    for id in &ids {
        let body = device.ask(&GetPage { id: *id }).unwrap().page.body;
        for link in find_links(&body) {
            if let LinkTarget::Page(target) = link.target {
                assert!(ids.contains(&target), "{name}: a link to a page it holds");
            }
        }
    }
}

#[test]
#[ignore = "adds a fixture; see the guide"]
fn add() {
    let name = std::env::var("WA_NEW_GOLDEN").unwrap();
    assert!(
        name.starts_with("export-"),
        "export fixtures are named export-*"
    );
    let folder = root().join(&name);
    assert!(!folder.exists(), "fixtures are only ever added");
    assert_eq!(hashes(), manifest(), "earlier fixtures changed");
    let device = Device::new(Fence::Dev);
    device
        .ask(&wa_api::CreateVault {
            passphrase: super::super::PASSPHRASE.to_owned(),
        })
        .unwrap();
    let tree = device.ask(&Binder).unwrap();
    let book = tree.first().unwrap();
    for (node, label) in [
        (book, "Draft 1"),
        (book.children.first().unwrap(), "Before the cut"),
    ] {
        let call = TakeSnapshot {
            id: node.page.id,
            label: label.to_owned(),
        };
        device.ask(&call).unwrap();
    }
    add_marks(&device);
    let path = folder.to_str().unwrap().to_owned();
    device
        .ask(&ExportToFolder {
            path,
            scope: ExportScope::Vault,
        })
        .unwrap();
    let mut lines = String::new();
    for (file, hash) in hashes() {
        writeln!(lines, "{hash}  {file}").unwrap();
    }
    fsx::write_atomic(&root().join("MANIFEST.sha256"), lines.as_bytes()).unwrap();
}
