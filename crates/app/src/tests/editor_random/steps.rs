//! One random step: what a writer, a device or another device does next.

use std::collections::BTreeSet;

use wa_api::{
    Capture, FileCapture, FileMode, GetPage, ListSnapshots, LockVault, PurgePage, RestoreSnapshot,
    SyncNow, TakeSnapshot, TrashPage,
};
use wa_domain::PageId;

use super::super::editor::{Editor, disk};
use super::super::join::unlock;
use super::super::remote::Cloud;
use super::super::{Device, PASSPHRASE};
use super::{Dice, tokens, unsaved, writing};
use crate::fence::Fence;

/// Everything one run works with.
pub(super) struct Run {
    /// Each device with its page screen.
    pub(super) all: Vec<(Device, Editor)>,
    pub(super) cloud: Cloud,
    pub(super) dice: Dice,
    /// What nobody typed over or deleted, which must not get lost.
    pub(super) owed: BTreeSet<String>,
    /// Pages nobody touches.
    pub(super) untouched: BTreeSet<PageId>,
    /// Whether details are edited too: copies made for them hold the text as well.
    pub(super) forms: bool,
    pub(super) next: u32,
}

impl Run {
    /// A token nobody typed before.
    fn token(&mut self, kind: char) -> String {
        self.next += 1;
        format!("[{kind}{}]", self.next)
    }
}

/// Does one random thing on one random device.
pub(super) fn step(run: &mut Run) {
    let at = usize::try_from(run.dice.roll(3)).unwrap();
    let rolled = run.dice.roll(24);
    let rolled = if run.forms || !(7..=8).contains(&rolled) {
        rolled
    } else {
        0
    };
    match rolled {
        0..=5 => type_text(run, at),
        6 => type_during_a_save(run, at),
        7..=8 => details(run, at, rolled == 7),
        9..=13 => {
            run.all[at].0.ask(&SyncNow).unwrap();
        },
        14 => {
            let (device, editor) = &mut run.all[at];
            editor.refresh(device);
        },
        15 => switch(run, at),
        16 => {
            let (device, editor) = &mut run.all[at];
            disk(device, false);
            editor.pump(device);
            disk(device, true);
        },
        17 => lock_and_cut(run, at),
        18 => restart(run, at),
        19 => purge(run, at),
        20 => snapshot(run, at, false),
        21 => snapshot(run, at, true),
        _ => append(run, at),
    }
}

/// Types over what the screen shows.
fn type_text(run: &mut Run, at: usize) {
    let text = run.token('t');
    let pump = run.dice.roll(4) > 0;
    let (device, editor) = &mut run.all[at];
    for old in tokens(&editor.text) {
        run.owed.remove(&old);
    }
    run.owed.insert(text.clone());
    editor.type_text(&text);
    if pump {
        editor.pump(device);
    }
}

/// Types, sends that save, and types again before its answer comes back.
fn type_during_a_save(run: &mut Run, at: usize) {
    let (first, second) = (run.token('t'), run.token('t'));
    let (device, editor) = &mut run.all[at];
    for old in tokens(&editor.text) {
        run.owed.remove(&old);
    }
    run.owed.insert(second.clone());
    editor.type_text(&first);
    let job = editor.queue.take();
    editor.type_text(&second);
    if let Some(job) = job {
        editor.send(device, &job);
    }
}

/// Changes the synopsis, or the tags and a sheet value.
fn details(run: &mut Run, at: usize, synopsis: bool) {
    let text = run.token(if synopsis { 's' } else { 'g' });
    let (device, editor) = &mut run.all[at];
    let form = &editor.form;
    let old = if synopsis {
        form.synopsis.clone()
    } else {
        format!("{:?} {:?}", form.tags, form.fields)
    };
    for gone in tokens(&old) {
        run.owed.remove(&gone);
    }
    run.owed.insert(text.clone());
    if synopsis {
        editor.type_synopsis(&text);
    } else {
        editor.type_tags(&text);
    }
    editor.pump(device);
}

/// Opens another page once what waits is saved, as the UI does.
fn switch(run: &mut Run, at: usize) {
    let id = run.dice.pick();
    let (device, editor) = &mut run.all[at];
    editor.pump(device);
    if !editor.queue.waiting() {
        editor.switch(device, id);
    }
}

/// Locks, saves while locked, unlocks, and syncs through a remote that drops out.
fn lock_and_cut(run: &mut Run, at: usize) {
    let cut = usize::try_from(run.dice.roll(12)).unwrap();
    let (device, editor) = &mut run.all[at];
    device.ask(&LockVault).unwrap();
    editor.pump(device);
    unlock(device, PASSPHRASE).unwrap();
    run.cloud.cut_after(cut);
    device.manager.lock().live = Some(Box::new(run.cloud.clone()));
    device.ask(&SyncNow).unwrap();
    run.cloud.heal();
}

/// The app stops at once and starts again: what only its memory held is gone.
fn restart(run: &mut Run, at: usize) {
    let (device, editor) = run.all.remove(at);
    let mut somewhere = writing(&device, &run.untouched);
    for (other, _) in &run.all {
        somewhere.extend(writing(other, &run.untouched));
    }
    for gone in unsaved(&editor).difference(&somewhere) {
        run.owed.remove(gone);
    }
    let device = device.restart(Fence::Dev);
    unlock(&device, PASSPHRASE).unwrap();
    device.manager.lock().live = Some(Box::new(run.cloud.clone()));
    let mut fresh = Editor::default();
    fresh.switch(&device, run.dice.pick());
    run.all.insert(at, (device, fresh));
}

/// Deletes a page for good: what this device holds of it was seen and deleted.
fn purge(run: &mut Run, at: usize) {
    let id = run.dice.pick();
    let device = &run.all[at].0;
    let Ok(view) = device.ask(&GetPage { id }) else {
        return;
    };
    let meta = &view.page.meta;
    let seen = format!(
        "{} {} {:?} {:?}",
        view.page.body, meta.synopsis, meta.tags, meta.fields
    );
    device.ask(&TrashPage { id }).unwrap();
    device.ask(&PurgePage { id }).unwrap();
    for gone in tokens(&seen) {
        run.owed.remove(&gone);
    }
}

/// Takes a snapshot of the page on screen, or puts back its newest one.
fn snapshot(run: &mut Run, at: usize, restore: bool) {
    let (device, editor) = &mut run.all[at];
    let id = editor.id();
    if !restore {
        let _gone = device.ask(&TakeSnapshot {
            id,
            label: "random".to_owned(),
        });
        return;
    }
    let newest = device
        .ask(&ListSnapshots { id })
        .ok()
        .and_then(|list| list.first().cloned());
    if let Some(snapshot) = newest {
        let _gone = device.ask(&RestoreSnapshot {
            snapshot: snapshot.id,
        });
        editor.reopen(device);
    }
}

/// Captures a line and appends it to the page on screen.
fn append(run: &mut Run, at: usize) {
    let text = run.token('c');
    let (device, editor) = &mut run.all[at];
    let capture = device.ask(&Capture { text: text.clone() }).unwrap();
    run.owed.insert(text);
    let target = editor.id();
    let _gone = device.ask(&FileCapture {
        capture,
        target,
        mode: FileMode::Append,
    });
}
