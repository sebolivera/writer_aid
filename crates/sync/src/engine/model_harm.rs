//! What goes wrong in the model: losses, backups put back, clones, outages and swaps.

use std::collections::BTreeMap;

use super::model::{DEVICES, Op};
use super::model_remote::{Watched, stopped, swapped};
use crate::MemoryRemote;
use crate::layout::HEADER;
use crate::testkit::{Key, Replica};

/// A copy of everything a device has: its files and its base.
pub(super) type Backup = (BTreeMap<String, Vec<u8>>, Option<Vec<u8>>);

/// Does the harm of `op`; nothing for any other operation.
pub(super) fn harm(
    remote: &mut Watched,
    replicas: &mut [Replica],
    backups: &mut [Option<Backup>; DEVICES],
    op: &Op,
) {
    if let Some(replica) = outage(remote, op) {
        location(remote, &mut replicas[replica], op);
        return;
    }
    match *op {
        Op::LoseLocal(replica, at) => {
            if let Some(path) = object(&replicas[replica].files(), at) {
                replicas[replica].remove(&path);
            }
        },
        Op::LoseLocalHeader(replica) => replicas[replica].remove(HEADER),
        Op::LoseBase(replica) => replicas[replica].set_base(None),
        Op::Restart(replica) => replicas[replica].restart(),
        Op::Backup(replica) if is_open(&replicas[replica]) => {
            backups[replica] = Some(back_up(&replicas[replica]));
        },
        Op::Restore(replica, with_base) => {
            if let Some((files, base)) = &backups[replica] {
                let base = base.clone().filter(|_| with_base);
                go_back(&mut replicas[replica], files, base);
            }
        },
        Op::Clone(from, to) if from != to && is_open(&replicas[from]) => {
            let (files, base) = back_up(&replicas[from]);
            go_back(&mut replicas[to], &files, base);
        },
        Op::Rejoin(replica) => {
            go_back(&mut replicas[replica], &BTreeMap::new(), None);
            replicas[replica].kept.key = Key::Joining;
        },
        Op::Write(..)
        | Op::BadStamp(..)
        | Op::Purge(..)
        | Op::EditCopy(..)
        | Op::PurgeCopy(..)
        | Op::Open(_)
        | Op::Backup(_)
        | Op::Clone(..)
        | Op::Sync(_)
        | Op::Locked(_)
        | Op::Passphrase(_)
        | Op::Shadow(_)
        | Op::Fail(_)
        | Op::Cut(_)
        | Op::LoseRemote(_)
        | Op::Wiped(_)
        | Op::Headless(_)
        | Op::Swapped(..) => {},
    }
}

/// Harm to the remote alone; answers the device that syncs during it, if one does.
fn outage(remote: &mut Watched, op: &Op) -> Option<usize> {
    if let Op::Fail(fault) = *op {
        remote.inner.fail_next(fault);
    } else if let Op::Cut(calls) = *op {
        remote.calls_left = Some(calls);
    } else if let Op::LoseRemote(at) = *op {
        if let Some(path) = object(&remote.inner.snapshot(), at) {
            remote.inner.discard(&path);
        }
    } else if let Op::Wiped(replica) | Op::Headless(replica) | Op::Swapped(replica, ..) = *op {
        return Some(replica);
    }
    None
}

/// A round while the whole location is wrong, which is then put right again.
fn location(remote: &mut Watched, replica: &mut Replica, op: &Op) {
    if let Op::Swapped(_, header, at) = *op {
        swapped(remote, replica, (at, header));
        return;
    }
    let there = remote.inner.clone();
    if matches!(op, Op::Wiped(_)) {
        remote.inner = MemoryRemote::new();
    } else {
        remote.inner.discard(HEADER);
    }
    stopped(remote, replica);
    remote.inner = there;
}

/// The path of the object `at` in `files`, if there are that many.
fn object(files: &BTreeMap<String, Vec<u8>>, at: usize) -> Option<String> {
    files.keys().filter(|path| *path != HEADER).nth(at).cloned()
}

fn is_open(device: &Replica) -> bool {
    device.kept.key == Key::Open
}

fn back_up(device: &Replica) -> Backup {
    (device.files(), device.base())
}

/// Replaces everything a device has, its header included.
fn go_back(device: &mut Replica, files: &BTreeMap<String, Vec<u8>>, base: Option<Vec<u8>>) {
    for path in device.files().into_keys() {
        device.remove(&path);
    }
    for (path, bytes) in files {
        device.write(path, bytes);
    }
    device.set_base(base);
    device.kept.key = Key::Open;
}
