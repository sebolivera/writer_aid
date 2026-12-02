//! The model's world: what each operation does, and what it may and may not destroy.

use std::collections::BTreeSet;

use serde_json::json;
use tempfile::TempDir;

use super::model::{DEVICES, Op, SLOTS};
use super::model_harm::{Backup, harm};
use super::model_remote::Watched;
use super::model_texts::{self, Edits, Placed, gone, placed};
use crate::SyncError;
use crate::layout::HEADER;
use crate::testkit::{GONE, Key, Replica, Starts, built, page, passphrases, record, text};

/// Two devices, a remote, and what must not be lost.
pub(super) struct World {
    _dir: TempDir,
    pub(super) remote: Watched,
    pub(super) replicas: Vec<Replica>,
    backups: [Option<Backup>; DEVICES],
    edits: Edits,
    /// Passphrases that must open the vault in the end.
    pub(super) secrets: BTreeSet<Vec<u8>>,
    writes: usize,
    /// Slots whose page was created, on any device.
    created: BTreeSet<usize>,
}

impl World {
    pub(super) fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let mut replicas: Vec<Replica> = ["a", "b", "c"]
            .map(|name| Replica::new(dir.path(), name))
            .into();
        let mut remote = Watched::default();
        for replica in &mut replicas {
            replica.sync(&mut remote).unwrap();
            replica.kept.starts = Starts::Never;
        }
        Self {
            _dir: dir,
            remote,
            replicas,
            backups: [const { None }; DEVICES],
            edits: Edits::default(),
            secrets: BTreeSet::new(),
            writes: 0,
            created: BTreeSet::new(),
        }
    }

    fn new_text(&mut self, start: &str) -> String {
        self.writes += 1;
        format!("{start} {}", self.writes)
    }

    /// Does `op`, then checks every text and every text that had reached the remote.
    pub(super) fn apply(&mut self, op: &Op) {
        let (before, published) = (self.texts(), self.published());
        self.perform(op);
        if !matches!(
            op,
            Op::LoseLocal(..) | Op::LoseRemote(_) | Op::Restore(..) | Op::Clone(..) | Op::Rejoin(_)
        ) {
            let gone = self.edits.lost(&published, &self.published());
            assert!(gone.is_none(), "{op:?} took {gone:?} off the remote");
            let lost = self.edits.lost(&before, &self.texts());
            assert!(lost.is_none(), "{op:?} lost {lost:?}");
        }
    }

    fn perform(&mut self, op: &Op) {
        match *op {
            Op::Write(replica, slot) => self.write(replica, slot, None),
            Op::BadStamp(replica, slot, keeps) => self.write(replica, slot, Some(keeps)),
            Op::Purge(replica, slot) => self.purge(replica, &page(slot)),
            Op::EditCopy(replica, at) => {
                if let Some(copy) = self.copy(replica, at) {
                    self.edit(replica, &copy, None);
                }
            },
            Op::PurgeCopy(replica, at) => {
                if let Some(copy) = self.copy(replica, at) {
                    self.purge(replica, &copy);
                }
            },
            Op::Open(replica) => self.open(replica),
            Op::Sync(replica) => self.sync(replica),
            Op::Locked(replica) => {
                let key = self.replicas[replica].kept.key;
                if key == Key::Open {
                    self.replicas[replica].kept.key = Key::Locked;
                }
                self.sync(replica);
                self.replicas[replica].kept.key = key;
            },
            Op::Passphrase(replica) => self.passphrase(replica),
            Op::Shadow(slot) => self.shadow(slot),
            Op::Fail(_)
            | Op::Cut(_)
            | Op::LoseLocal(..)
            | Op::LoseRemote(_)
            | Op::LoseLocalHeader(_)
            | Op::LoseBase(_)
            | Op::Restart(_)
            | Op::Backup(_)
            | Op::Restore(..)
            | Op::Clone(..)
            | Op::Rejoin(_)
            | Op::Wiped(_)
            | Op::Headless(_)
            | Op::Swapped(..) => {
                harm(&mut self.remote, &mut self.replicas, &mut self.backups, op);
                self.forget_secrets();
            },
        }
    }

    /// Edits a page as the app does, or leaving the old stamp or none.
    /// Ids are random, so a page is created once, and one that is missing or purged here
    /// cannot be edited.
    fn write(&mut self, replica: usize, slot: usize, stamp: Option<bool>) {
        let path = page(slot);
        let shown = self.replicas[replica].read(&path);
        let unlocked = self.replicas[replica].kept.key == Key::Open;
        let open = unlocked
            && match &shown {
                Some(bytes) => !text(bytes).starts_with(GONE),
                None => !self.created.contains(&slot),
            };
        if !open {
            return;
        }
        self.created.insert(slot);
        self.edit(replica, &path, stamp);
    }

    fn edit(&mut self, replica: usize, path: &str, stamp: Option<bool>) {
        let shown = self.replicas[replica].read(path);
        let new = self.new_text("write");
        let mut version = shown.as_deref().map_or_else(|| json!({}), record);
        match stamp {
            None => self.replicas[replica].edit(path, &new),
            Some(keeps) => {
                version["text"] = json!(new);
                if !keeps {
                    version.as_object_mut().unwrap().remove(crate::lineage::KEY);
                }
                let bytes = serde_json::to_vec(&version).unwrap();
                self.replicas[replica].write(path, &bytes);
            },
        }
        if let Some(old) = shown {
            self.edits.add(placed(path, &old), new);
        }
    }

    fn purge(&mut self, replica: usize, path: &str) {
        let shown = self.replicas[replica].read(path);
        let open = self.replicas[replica].kept.key == Key::Open;
        let live = shown.filter(|it| open && !text(it).starts_with(GONE));
        if let Some(old) = live {
            let tombstone = self.new_text(GONE);
            self.replicas[replica].edit(path, &tombstone);
            self.edits.add(placed(path, &old), gone(path));
        }
    }

    /// The live conflict copy number `at` of an open device.
    fn copy(&self, replica: usize, at: usize) -> Option<String> {
        let device = &self.replicas[replica];
        let pages: Vec<String> = (0..SLOTS).map(page).collect();
        let copies = device.files().into_iter().filter(|(path, bytes)| {
            path != HEADER && !pages.contains(path) && !text(bytes).starts_with(GONE)
        });
        let open = device.kept.key == Key::Open;
        copies.map(|(path, _)| path).filter(|_| open).nth(at)
    }

    /// Unlocks a join, once it has its header, and imports what it set aside.
    fn open(&mut self, replica: usize) {
        let device = &mut self.replicas[replica];
        if device.read(HEADER).is_some() {
            device.kept.key = Key::Open;
            device.import();
        }
    }

    fn passphrase(&mut self, replica: usize) {
        let open = self.replicas[replica].kept.key == Key::Open;
        let Some(old) = self.replicas[replica].read(HEADER).filter(|_| open) else {
            return;
        };
        let secret = self.new_text("secret").into_bytes();
        for replaced in passphrases(&old) {
            self.secrets.remove(&replaced);
        }
        self.replicas[replica].write(HEADER, &secret);
        self.secrets.insert(secret);
    }

    /// A sync tool leaves another version of an existing page.
    fn shadow(&mut self, slot: usize) {
        if self.created.contains(&slot) {
            let new = self.new_text("shadow");
            let name = format!(" (conflicted copy {}).wa", self.writes);
            let path = page(slot).replace(".wa", &name);
            self.remote.inner.store(&path, &built(&new, None));
        }
    }

    fn sync(&mut self, replica: usize) {
        match self.replicas[replica].sync(&mut self.remote) {
            Ok(_) | Err(SyncError::Offline(_) | SyncError::Conflict(_)) => {},
            Err(err) => panic!("sync failed: {err}"),
        }
        self.remote.calls_left = None;
        self.replicas[replica].import();
    }

    /// Forgets the passphrases a fault removed from every header.
    fn forget_secrets(&mut self) {
        let here = self.replicas.iter().filter_map(|it| it.read(HEADER));
        let there = self.remote.inner.content(HEADER).map(<[u8]>::to_vec);
        let left: Vec<_> = here.chain(there).map(|it| passphrases(&it)).collect();
        self.secrets
            .retain(|secret| left.iter().any(|header| header.contains(secret)));
    }

    /// Every text in an object or conflict file on the remote.
    fn published(&self) -> BTreeSet<Placed> {
        model_texts::all(&self.remote.inner.snapshot()).collect()
    }

    /// Every text anywhere, also in versions set aside.
    fn texts(&self) -> BTreeSet<Placed> {
        let mut found = self.published();
        found.extend(self.replicas.iter().flat_map(model_texts::held));
        found
    }

    /// Pages and copies whose tombstone still exists anywhere.
    pub(super) fn purged(&self) -> Vec<String> {
        let texts = self.texts().into_iter();
        let purged = texts.filter(|(place, text)| *text == gone(place));
        purged.map(|(place, _)| place).collect()
    }
}
