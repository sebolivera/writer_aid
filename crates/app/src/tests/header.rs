//! `vault.json`: swapped or damaged headers are refused, and new passphrases survive.

use std::fs;

use wa_api::{CreateVault, LockVault, RecoverVault, SyncNow, SyncPhase};
use wa_sync::dropbox::RefreshToken;
use wa_sync::{Expect, Remote, RemoteEntry, RemoteError};
use wa_vault::HEADER_FILE;

use super::join::unlock;
use super::remote::{Cloud, config};
use super::{Device, PASSPHRASE, files_under};
use crate::fence::Fence;
use crate::sync::adopt;

const FRESH: &str = "a brand new recovery passphrase";

/// Replaces `vault.json` during the round's `at`-th call (0: the listing).
struct Swap {
    cloud: Cloud,
    header: Option<Vec<u8>>,
    at: usize,
}

impl Swap {
    fn tick(&mut self) {
        if self.at == 0 {
            if let Some(header) = self.header.take() {
                self.cloud.store(HEADER_FILE, &header);
            }
        } else {
            self.at -= 1;
        }
    }
}

impl Remote for Swap {
    fn list(&mut self) -> Result<Vec<RemoteEntry>, RemoteError> {
        self.tick();
        self.cloud.list()
    }

    fn get(&mut self, path: &str) -> Result<(Vec<u8>, String), RemoteError> {
        self.tick();
        self.cloud.get(path)
    }

    fn put(&mut self, path: &str, bytes: &[u8], expect: &Expect) -> Result<String, RemoteError> {
        self.cloud.put(path, bytes, expect)
    }

    fn delete(&mut self, path: &str, rev: &str) -> Result<(), RemoteError> {
        self.cloud.delete(path, rev)
    }
}

/// Another vault's header, and bytes that are no header.
fn intruders() -> [Vec<u8>; 2] {
    let (other, _words) = Device::created();
    let foreign = fs::read(other.vault_dir().join(HEADER_FILE)).unwrap();
    [foreign, b"{".to_vec()]
}

#[test]
fn a_header_swapped_during_a_round_never_replaces_ours() {
    for header in intruders() {
        for at in 0..2 {
            let cloud = Cloud::default();
            let (laptop, _words) = Device::created();
            cloud.link(&laptop).unwrap();
            let here = files_under(&laptop.vault_dir());
            let swap = Swap {
                cloud,
                header: Some(header.clone()),
                at,
            };
            laptop.manager.lock().live = Some(Box::new(swap));
            let status = laptop.ask(&SyncNow).unwrap();
            assert!(matches!(status.phase, SyncPhase::Error(_)), "{status:?}");
            assert!(files_under(&laptop.vault_dir()) == here, "untouched");
            laptop.ask(&LockVault).unwrap();
            unlock(&laptop, PASSPHRASE).unwrap();
        }
    }
}

#[test]
fn a_header_swapped_during_a_join_is_not_installed() {
    for header in intruders() {
        let source = Cloud::default();
        let (laptop, _words) = Device::created();
        source.link(&laptop).unwrap();
        for at in 1..source.files().len() + 3 {
            let cloud = Cloud::default();
            for (path, bytes) in source.files() {
                cloud.store(&path, &bytes);
            }
            let phone = Device::new(Fence::Dev);
            let swap = Swap {
                cloud,
                header: Some(header.clone()),
                at,
            };
            let token = Some(RefreshToken::new("synthetic".to_owned()));
            drop(adopt(&phone.manager, config(), token, Box::new(swap)));
            let installed = fs::read(phone.vault_dir().join(HEADER_FILE)).ok();
            assert!(installed.as_ref() != Some(&header), "call {at}");
        }
    }
}

#[test]
fn a_passphrase_recovered_during_a_join_survives_sync_and_relinking() {
    let source = Cloud::default();
    let laptop = Device::new(Fence::Release);
    let passphrase = PASSPHRASE.to_owned();
    let created = laptop.ask(&CreateVault { passphrase }).unwrap();
    source.link(&laptop).unwrap();
    let whole = source.files();
    for relink in [false, true] {
        let cloud = Cloud::default();
        for (path, bytes) in &whole {
            cloud.store(path, bytes);
        }
        let mut phone = Device::new(Fence::Release);
        cloud.cut_after(3 + whole.len() - 1);
        cloud.link(&phone).unwrap();
        cloud.heal();
        if relink {
            phone = phone.restart(Fence::Release);
        }
        let phrase = created.recovery_phrase.clone();
        let new_passphrase = FRESH.to_owned();
        phone
            .ask(&RecoverVault {
                phrase,
                new_passphrase,
            })
            .unwrap();
        let status = if relink {
            cloud.link(&phone).unwrap()
        } else {
            phone.ask(&SyncNow).unwrap()
        };
        assert_eq!(status.phase, SyncPhase::Idle, "{status:?}");
        for either in [FRESH, PASSPHRASE] {
            phone.ask(&LockVault).unwrap();
            unlock(&phone, either).unwrap();
        }
        let here = fs::read(phone.vault_dir().join(HEADER_FILE)).unwrap();
        assert!(cloud.files().get(HEADER_FILE) == Some(&here), "both sides");
    }
}

#[test]
fn a_recovered_passphrase_survives_relinking_without_a_base() {
    let cloud = Cloud::default();
    let (laptop, phrase) = Device::created();
    cloud.link(&laptop).unwrap();
    let new_passphrase = FRESH.to_owned();
    laptop
        .ask(&RecoverVault {
            phrase,
            new_passphrase,
        })
        .unwrap();
    fs::remove_file(laptop.manager.paths.sync_state()).unwrap();
    laptop.ask(&SyncNow).unwrap();
    laptop.ask(&LockVault).unwrap();
    unlock(&laptop, FRESH).unwrap();
}
