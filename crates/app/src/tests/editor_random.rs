//! Random typing (also while a save is on its way), details, tags and sheet values, page
//! switches, syncs, failures, locks, restarts, purges, snapshot restores and inbox appends
//! on three devices, each with the real save queue. Whatever nobody typed over or deleted
//! must reach every device, and copies stay few.

mod steps;

use std::collections::BTreeSet;
use std::fmt::Write as _;

use serde_json::Value;
use wa_domain::{Id, PageId};
use wa_vault::ObjectKind;
use wa_workspace::demo_page_id;

use self::steps::{Run, step};
use super::editor::Editor;
use super::join::unlock;
use super::lineage::{pair, settle};
use super::remote::Cloud;
use super::{Device, PASSPHRASE};
use crate::fence::Fence;

/// The pages the editors work on.
const PAGES: [&str; 3] = ["s_lamp", "s_supper", "s_rules"];
/// Steps of one run.
const STEPS: u32 = 30;

/// A small repeatable random number generator (xorshift).
pub(super) struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % sides
    }

    fn pick(&mut self) -> PageId {
        let at = usize::try_from(self.roll(3)).unwrap();
        demo_page_id(PAGES[at])
    }
}

/// Every `[...]` token in `text`: each one stands for one thing a writer typed.
fn tokens(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split('[').skip(1).filter_map(|rest| {
        let (inside, _) = rest.split_once(']')?;
        Some(format!("[{inside}]"))
    })
}

/// The tokens of a record: its text, synopsis, tags and sheet values.
fn record_tokens(record: &Value, found: &mut BTreeSet<String>) {
    let text = format!(
        "{} {} {}",
        record["body"], record["meta"]["synopsis"], record["meta"]["tags"]
    );
    found.extend(tokens(&format!("{text} {}", record["meta"]["fields"])));
}

/// Every record of `kind` on disk, except those in `skip`.
fn records(device: &Device, kind: ObjectKind, skip: &BTreeSet<PageId>) -> Vec<(PageId, Value)> {
    let mut inner = device.manager.lock();
    let vault = inner.session.unlocked_mut().unwrap().vault();
    let ids = vault.list(kind).unwrap().into_iter().map(Id::from_bytes);
    let all = ids.filter(|id| !skip.contains(id)).map(|id: PageId| {
        let plain = vault.read(kind, &id).unwrap().unwrap();
        (id, serde_json::from_slice(&plain).unwrap())
    });
    all.collect()
}

/// The tokens on disk, in pages and snapshots, except on the pages nobody touches.
fn writing(device: &Device, untouched: &BTreeSet<PageId>) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for (_, record) in records(device, ObjectKind::Page, untouched) {
        record_tokens(&record, &mut found);
    }
    for (_, record) in records(device, ObjectKind::Snapshot, &BTreeSet::new()) {
        record_tokens(&record, &mut found);
    }
    found
}

/// Pages on disk tagged `conflict`.
fn copies(device: &Device) -> usize {
    let pages = records(device, ObjectKind::Page, &BTreeSet::new()).into_iter();
    let tagged =
        pages.filter(|(_, record)| record["meta"]["tags"].to_string().contains("\"conflict\""));
    tagged.count()
}

/// What the screen holds that its queue has not saved yet: only the page on screen can
/// hold any, as pages are switched once everything is saved.
fn unsaved(editor: &Editor) -> BTreeSet<String> {
    let id = editor.id();
    let mut held = String::new();
    if editor.queue.unsaved_text(id) {
        held.push_str(&editor.text);
    }
    if editor.queue.unsaved(id) {
        let form = &editor.form;
        write!(
            held,
            " {:?} {:?} {:?}",
            form.synopsis, form.tags, form.fields
        )
        .unwrap();
    }
    tokens(&held).collect()
}

fn run(seed: u64) {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    let tablet = Device::new(Fence::Dev);
    cloud.link(&tablet).unwrap();
    unlock(&tablet, PASSPHRASE).unwrap();
    let all = [laptop, phone, tablet].map(|device| {
        let editor = Editor::open(&device);
        (device, editor)
    });
    let mut untouched: BTreeSet<PageId> = records(&all[0].0, ObjectKind::Page, &BTreeSet::new())
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    for key in PAGES {
        untouched.remove(&demo_page_id(key));
    }
    let mut run = Run {
        all: all.into(),
        cloud,
        dice: Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1),
        owed: BTreeSet::new(),
        untouched,
        forms: seed.is_multiple_of(2),
        next: 0,
    };
    for number in 0..STEPS {
        step(&mut run);
        let mut somewhere = BTreeSet::new();
        for (device, editor) in &run.all {
            somewhere.extend(writing(device, &run.untouched));
            somewhere.extend(unsaved(editor));
        }
        let lost: Vec<_> = run.owed.difference(&somewhere).collect();
        assert!(lost.is_empty(), "seed {seed}, step {number}: {lost:?}");
    }
    finish(seed, &mut run);
}

/// Saves everything, syncs until quiet, and checks every device.
fn finish(seed: u64, run: &mut Run) {
    for (device, editor) in &mut run.all {
        device.manager.lock().live = Some(Box::new(run.cloud.clone()));
        editor.pump(device);
        assert!(editor.queue.idle(), "seed {seed}: everything is saved");
    }
    let devices: Vec<&Device> = run.all.iter().map(|(device, _)| device).collect();
    for _ in 0..3 {
        settle(&devices);
    }
    let files = run.cloud.files();
    settle(&devices);
    assert!(run.cloud.files() == files, "seed {seed}: never quiet");
    for device in devices {
        let found = writing(device, &run.untouched);
        let lost: Vec<_> = run.owed.difference(&found).collect();
        assert!(lost.is_empty(), "seed {seed} lost {lost:?}");
        let made = copies(device);
        assert!(
            made <= 12,
            "seed {seed}: {made} copies, never one per change"
        );
    }
}

#[test]
fn whatever_nobody_typed_over_or_deleted_reaches_every_device() {
    let cases = std::env::var("WA_EDITOR_CASES").ok();
    let cases = cases.and_then(|it| it.parse().ok()).unwrap_or(30);
    for seed in 1..=cases {
        run(seed);
    }
}
