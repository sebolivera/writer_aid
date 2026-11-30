//! Create, unlock, recover, lock, settings, and the device identity.

use wa_api::{
    ApiError, Binder, CreateVault, GetPage, GetSession, GetSettings, LockVault, RecoverVault,
    SaveBody, SessionState, SetSettings, Settings, Theme, UnlockVault,
};
use wa_domain::Id;
use wa_vault::fsx;
use wa_workspace::demo_page_id;

use super::{Device, PASSPHRASE, contains, files_under};
use crate::fence::Fence;

fn unlock(device: &Device, passphrase: &str) -> Result<(), ApiError> {
    device.ask(&UnlockVault {
        passphrase: passphrase.to_owned(),
    })
}

#[test]
fn a_saved_page_survives_lock_unlock_and_restart() {
    let (device, words) = Device::created();
    assert_eq!(words.len(), 24, "24 recovery words");
    let status = device.ask(&GetSession).unwrap();
    assert_eq!(status.state, SessionState::Unlocked, "open after create");
    assert!(status.synthetic, "development builds make synthetic vaults");
    let id = demo_page_id("s_arrival");
    let body = "The keeper counted the ships twice that night.";
    device
        .ask(&SaveBody {
            id,
            body: body.to_owned(),
        })
        .unwrap();
    device.ask(&LockVault).unwrap();
    let locked = device.ask(&GetPage { id });
    assert!(matches!(locked, Err(ApiError::Locked)), "{locked:?}");
    unlock(&device, PASSPHRASE).unwrap();
    assert_eq!(
        device.ask(&GetPage { id }).unwrap().page.body,
        body,
        "after unlock"
    );
    let device = device.restart(Fence::Dev);
    assert_eq!(
        device.state(),
        SessionState::Locked,
        "a restart starts locked"
    );
    unlock(&device, PASSPHRASE).unwrap();
    assert_eq!(
        device.ask(&GetPage { id }).unwrap().page.body,
        body,
        "after restart"
    );
    for (path, bytes) in files_under(device.dir.path()) {
        assert!(
            !contains(&bytes, body.as_bytes()),
            "plaintext in {}",
            path.display()
        );
    }
}

#[test]
fn a_wrong_passphrase_is_refused() {
    let (device, _words) = Device::created();
    device.ask(&LockVault).unwrap();
    let wrong = unlock(&device, "not the passphrase at all");
    assert!(matches!(wrong, Err(ApiError::BadSecret)), "{wrong:?}");
    assert_eq!(device.state(), SessionState::Locked, "still locked");
}

#[test]
fn the_recovery_phrase_sets_a_new_passphrase() {
    let (device, words) = Device::created();
    device.ask(&LockVault).unwrap();
    let fresh = "a brand new passphrase for this vault";
    device
        .ask(&RecoverVault {
            phrase: words,
            new_passphrase: fresh.to_owned(),
        })
        .unwrap();
    assert_eq!(device.state(), SessionState::Unlocked, "recovering opens");
    device.ask(&LockVault).unwrap();
    let old = unlock(&device, PASSPHRASE);
    assert!(matches!(old, Err(ApiError::BadSecret)), "{old:?}");
    unlock(&device, fresh).unwrap();
    assert!(
        !device.ask(&Binder).unwrap().is_empty(),
        "the writing is there"
    );
}

#[test]
fn a_mistyped_word_is_reported_by_position() {
    let (device, mut words) = Device::created();
    device.ask(&LockVault).unwrap();
    words[4] = "notaword".to_owned();
    let typo = device.ask(&RecoverVault {
        phrase: words,
        new_passphrase: "another passphrase long enough".to_owned(),
    });
    assert!(
        matches!(&typo, Err(ApiError::Invalid(reason)) if reason.contains("word 5")),
        "{typo:?}"
    );
}

#[test]
fn content_calls_need_an_open_vault() {
    let device = Device::new(Fence::Dev);
    let none = device.ask(&Binder);
    assert!(matches!(none, Err(ApiError::NoVault)), "{none:?}");
    let weak = device.ask(&CreateVault {
        passphrase: "short".to_owned(),
    });
    assert!(matches!(weak, Err(ApiError::Invalid(_))), "{weak:?}");
    let create = CreateVault {
        passphrase: PASSPHRASE.to_owned(),
    };
    device.ask(&create).unwrap();
    let twice = device.ask(&create);
    assert!(matches!(twice, Err(ApiError::Invalid(_))), "{twice:?}");
    device.ask(&LockVault).unwrap();
    let locked = device.ask(&Binder);
    assert!(matches!(locked, Err(ApiError::Locked)), "{locked:?}");
}

#[test]
fn unreadable_files_are_skipped_and_kept() {
    let (device, _words) = Device::created();
    device.ask(&LockVault).unwrap();
    let stray = device
        .vault_dir()
        .join("pages")
        .join(format!("{}.wa", Id::<()>::from_bytes([7; 16])));
    fsx::write_atomic(&stray, b"not an envelope").unwrap();
    unlock(&device, PASSPHRASE).unwrap();
    assert!(!device.ask(&Binder).unwrap().is_empty(), "the rest opens");
    assert!(stray.is_file(), "never deleted");
}

#[test]
fn settings_stay_on_the_device() {
    let device = Device::new(Fence::Dev);
    let mut settings = device.ask(&GetSettings).unwrap();
    assert_eq!(settings, Settings::default(), "defaults first");
    settings.auto_lock_minutes = 3;
    settings.theme = Theme::Dark;
    device
        .ask(&SetSettings {
            settings: settings.clone(),
        })
        .unwrap();
    let device = device.restart(Fence::Dev);
    assert_eq!(device.ask(&GetSettings).unwrap(), settings, "saved");
    settings.editor.font_size = 200;
    let huge = device.ask(&SetSettings { settings });
    assert!(matches!(huge, Err(ApiError::Invalid(_))), "{huge:?}");
}

#[test]
fn the_device_keeps_its_id_and_name() {
    let device = Device::new(Fence::Dev);
    let first = device.manager.lock().device.clone();
    assert_eq!(first.name, "Desktop", "default name on desktop");
    let device = device.restart(Fence::Dev);
    assert_eq!(
        device.manager.lock().device,
        first,
        "same device after a restart"
    );
    assert_eq!(
        device.ask(&GetSession).unwrap().device_name,
        "Desktop",
        "in the status"
    );
}

#[test]
fn concurrent_creates_make_one_vault_whose_words_recover_it() {
    let device = Device::new(Fence::Dev);
    let create = || {
        device.ask(&CreateVault {
            passphrase: PASSPHRASE.to_owned(),
        })
    };
    let results: Vec<_> = std::thread::scope(|scope| {
        let workers: [_; 3] = std::array::from_fn(|_| scope.spawn(create));
        workers
            .map(|worker| worker.join().unwrap())
            .into_iter()
            .collect()
    });
    let mut made = results.into_iter().filter_map(Result::ok);
    let created = made.next().expect("one create succeeds");
    assert!(made.next().is_none(), "the others are refused");
    device.ask(&LockVault).unwrap();
    device
        .ask(&RecoverVault {
            phrase: created.recovery_phrase,
            new_passphrase: "another synthetic test passphrase".to_owned(),
        })
        .unwrap();
    assert_eq!(
        device.state(),
        SessionState::Unlocked,
        "the shown words fit"
    );
}
