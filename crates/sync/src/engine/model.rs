//! Property test: two replicas and one remote converge, and no write is lost.
//!
//! A write may only disappear when a replica that showed it was later changed on purpose
//! (edited or deleted there). Every other write must end up in the final files or in a
//! sink. The header is excluded from that check: by design its remote version wins.

use proptest::prelude::*;
use tempfile::TempDir;

use crate::testkit::{Replica, page};
use crate::{Fault, MemoryRemote, SyncError};

/// Paths touched: three pages and the header.
const SLOTS: usize = 4;

#[derive(Debug, Clone)]
enum Op {
    Write(usize, usize),
    Delete(usize, usize),
    Sync(usize),
    Fail(Fault),
}

fn op() -> impl Strategy<Value = Op> {
    let fault = prop_oneof![
        Just(Fault::Offline),
        Just(Fault::Conflict),
        Just(Fault::LostReply)
    ];
    prop_oneof![
        4 => (0..2_usize, 0..SLOTS).prop_map(|(replica, slot)| Op::Write(replica, slot)),
        2 => (0..2_usize, 0..SLOTS).prop_map(|(replica, slot)| Op::Delete(replica, slot)),
        4 => (0..2_usize).prop_map(Op::Sync),
        1 => fault.prop_map(Op::Fail),
    ]
}

fn slot_path(slot: usize) -> String {
    if slot + 1 == SLOTS {
        "vault.json".to_owned()
    } else {
        page(slot)
    }
}

struct Written {
    path: String,
    content: Vec<u8>,
    replaced_on_purpose: bool,
}

struct World {
    _dir: TempDir,
    remote: MemoryRemote,
    replicas: Vec<Replica>,
    writes: Vec<Written>,
}

impl World {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let replicas = vec![Replica::new(dir.path(), "a"), Replica::new(dir.path(), "b")];
        Self {
            _dir: dir,
            remote: MemoryRemote::new(),
            replicas,
            writes: Vec::new(),
        }
    }

    fn apply(&mut self, op: &Op) {
        match *op {
            Op::Write(replica, slot) => {
                let path = slot_path(slot);
                self.replace(replica, &path);
                let content = format!("write {} on {replica}", self.writes.len()).into_bytes();
                self.replicas[replica].write(&path, &content);
                self.writes.push(Written {
                    path,
                    content,
                    replaced_on_purpose: false,
                });
            },
            Op::Delete(replica, slot) => {
                let path = slot_path(slot);
                self.replace(replica, &path);
                self.replicas[replica].remove(&path);
            },
            Op::Sync(replica) => match self.replicas[replica].sync(&mut self.remote) {
                Ok(_) | Err(SyncError::Offline(_)) => {},
                Err(err) => panic!("sync failed: {err}"),
            },
            Op::Fail(fault) => self.remote.fail_next(fault),
        }
    }

    /// The version `replica` shows for `path` is about to be changed on purpose.
    fn replace(&mut self, replica: usize, path: &str) {
        let Some(shown) = self.replicas[replica].read(path) else {
            return;
        };
        for written in &mut self.writes {
            if written.path == path && written.content == shown {
                written.replaced_on_purpose = true;
            }
        }
    }

    fn is_kept(&self, written: &Written) -> bool {
        let entry = (written.path.clone(), written.content.clone());
        self.remote.content(&written.path) == Some(written.content.as_slice())
            || self
                .replicas
                .iter()
                .any(|replica| replica.kept.0.contains(&entry))
    }
}

fn run(ops: &[Op]) {
    let mut world = World::new();
    for op in ops {
        world.apply(op);
    }
    world.remote.heal();
    for replica in [0, 1, 0, 1] {
        world.replicas[replica].sync(&mut world.remote).unwrap();
    }
    let remote = world.remote.snapshot();
    for replica in &world.replicas {
        assert_eq!(replica.files(), remote, "replica equals the remote");
    }
    for written in &world.writes {
        let must_survive = !written.replaced_on_purpose && written.path != "vault.json";
        assert!(
            !must_survive || world.is_kept(written),
            "lost a write to {}",
            written.path
        );
    }
    for replica in &mut world.replicas {
        assert!(
            replica.sync(&mut world.remote).unwrap().is_empty(),
            "converged rounds are quiet"
        );
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(96))]

    #[test]
    fn replicas_converge_and_lose_nothing(ops in prop::collection::vec(op(), 1..60)) {
        run(&ops);
    }
}
