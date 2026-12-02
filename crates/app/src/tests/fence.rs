//! The dev-vault fence, as a policy and as enforced by the session.

use std::path::Path;

use secrecy::SecretString;
use wa_api::{ApiError, ConnectFolder, GetSession, RecoverVault, SessionState, UnlockVault};
use wa_vault::{KdfParams, Profile, Vault};

use super::{Device, PASSPHRASE};
use crate::fence::Fence;

fn make_vault(dir: &Path, profile: Profile) -> Vec<String> {
    let kdf = match profile {
        Profile::Real => KdfParams::default(),
        Profile::Synthetic => KdfParams::fast_insecure(),
    };
    let (_vault, phrase) =
        Vault::create(dir, &SecretString::from(PASSPHRASE), profile, kdf).unwrap();
    phrase.words().split(' ').map(str::to_owned).collect()
}

fn unlock(device: &Device) -> Result<(), ApiError> {
    device.ask(&UnlockVault {
        passphrase: PASSPHRASE.to_owned(),
    })
}

#[test]
fn each_build_opens_only_its_own_profile() {
    assert!(
        Fence::Dev.allows(Profile::Synthetic),
        "dev opens synthetic vaults"
    );
    assert!(
        !Fence::Dev.allows(Profile::Real),
        "dev never opens real writing"
    );
    assert!(
        Fence::Release.allows(Profile::Real),
        "release opens real vaults"
    );
    assert!(
        !Fence::Release.allows(Profile::Synthetic),
        "release refuses synthetic ones"
    );
    assert_eq!(
        Fence::Dev.profile(),
        Profile::Synthetic,
        "dev creates synthetic"
    );
    assert_eq!(
        Fence::Release.profile(),
        Profile::Real,
        "release creates real"
    );
    assert_eq!(
        Fence::current() == Fence::Dev,
        cfg!(debug_assertions),
        "debug builds are fenced"
    );
}

#[test]
fn dev_builds_use_their_own_folder_fast_keys_and_demo_data() {
    let root = Path::new("/data/app");
    assert_eq!(Fence::Dev.data_root(root), root.join("dev"), "dev/ inside");
    assert_eq!(Fence::Release.data_root(root), root, "the folder itself");
    assert_eq!(
        Fence::Dev.kdf().unwrap(),
        KdfParams::fast_insecure(),
        "fast keys"
    );
    assert!(Fence::Dev.seeds_demo(), "demo world in dev");
    assert!(!Fence::Release.seeds_demo(), "starter pages in release");
}

#[test]
fn release_keys_never_go_below_the_floor() {
    assert!(
        Fence::Release.kdf().unwrap().meets_floor(),
        "calibrated from the floor up"
    );
}

#[test]
fn a_dev_build_refuses_a_real_vault() {
    let device = Device::new(Fence::Dev);
    let words = make_vault(&device.vault_dir(), Profile::Real);
    let device = device.restart(Fence::Dev);
    let status = device.ask(&GetSession).unwrap();
    assert_eq!(status.state, SessionState::Locked, "a vault is there");
    assert!(!status.synthetic, "and it is real");
    let opened = unlock(&device);
    assert!(
        matches!(opened, Err(ApiError::Unsupported(_))),
        "{opened:?}"
    );
    let recovered = device.ask(&RecoverVault {
        phrase: words,
        new_passphrase: "a new passphrase that must not land".to_owned(),
    });
    assert!(
        matches!(recovered, Err(ApiError::Unsupported(_))),
        "{recovered:?}"
    );
    assert_eq!(device.state(), SessionState::Locked, "never opened");
}

#[test]
fn a_release_build_refuses_a_synthetic_vault() {
    let device = Device::new(Fence::Release);
    make_vault(&device.vault_dir(), Profile::Synthetic);
    let device = device.restart(Fence::Release);
    let opened = unlock(&device);
    assert!(
        matches!(opened, Err(ApiError::Unsupported(_))),
        "{opened:?}"
    );
    assert_eq!(device.state(), SessionState::Locked, "never opened");
}

#[test]
fn a_dev_build_never_syncs_a_real_vault() {
    let remote = tempfile::tempdir().unwrap();
    make_vault(&remote.path().join(wa_sync::FORMAT_DIR), Profile::Real);
    let device = Device::new(Fence::Dev);
    let connected = device.ask(&ConnectFolder {
        path: remote.path().to_str().unwrap().to_owned(),
    });
    assert!(
        matches!(connected, Err(ApiError::Unsupported(_))),
        "{connected:?}"
    );
    assert!(!device.vault_dir().exists(), "nothing was downloaded");
    assert_eq!(device.ask(&GetSession).unwrap().sync, None, "not connected");
}

#[test]
fn a_dev_build_refuses_to_recover_a_real_vault_marked_synthetic_by_hand() {
    let device = Device::new(Fence::Dev);
    let words = make_vault(&device.vault_dir(), Profile::Real);
    let header = device.vault_dir().join("vault.json");
    let text = std::fs::read_to_string(&header).unwrap();
    let flipped = text.replace("\"real\"", "\"synthetic\"");
    wa_vault::fsx::write_atomic(&header, flipped.as_bytes()).unwrap();
    let device = device.restart(Fence::Dev);
    assert!(
        device.ask(&GetSession).unwrap().synthetic,
        "it claims synthetic"
    );
    let recovered = device.ask(&RecoverVault {
        phrase: words,
        new_passphrase: "a new passphrase that must not land".to_owned(),
    });
    assert!(
        matches!(recovered, Err(ApiError::BadSecret)),
        "the key knows its profile: {recovered:?}"
    );
    assert_eq!(
        std::fs::read_to_string(&header).unwrap(),
        flipped,
        "header untouched"
    );
}
