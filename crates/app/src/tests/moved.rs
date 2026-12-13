//! ADR 0020: a place whose `v2/vault.json` became the "moved" stub of a re-key stops
//! every round before any write, here and there, until this build can follow it.

use std::fs;

use wa_api::{LockVault, SyncNow, SyncPhase};

use super::Device;
use super::join::{save, unlock};
use super::lineage::{PAGE, pair, settle};
use super::remote::Cloud;
use crate::fence::Fence;
use crate::tests::PASSPHRASE;

#[test]
fn a_moved_vault_stops_every_round_and_changes_nothing() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    settle(&[&laptop, &phone]);
    let header: serde_json::Value = serde_json::from_slice(&cloud.files()["vault.json"]).unwrap();
    let stub = serde_json::json!({
        "format": 3, "moved": "v3",
        "vault_id": header["vault_id"], "key_check": header["key_check"],
    });
    cloud.store("vault.json", &serde_json::to_vec_pretty(&stub).unwrap());
    save(&phone, PAGE, "A late synthetic line from a stale device.");
    let remote = cloud.files();
    let here = fs::read(phone.vault_dir().join("vault.json")).unwrap();
    let status = phone.ask(&SyncNow).unwrap();
    assert!(
        matches!(&status.phase, SyncPhase::Error(why) if why.contains("update the app")),
        "{status:?}"
    );

    assert_eq!(cloud.files(), remote, "nothing changed on the remote");
    assert_eq!(
        fs::read(phone.vault_dir().join("vault.json")).unwrap(),
        here,
        "nor here"
    );
    phone.ask(&LockVault).unwrap();
    unlock(&phone, PASSPHRASE).unwrap();
    assert!(cloud.link(&phone).is_err(), "linking again is refused too");

    assert_eq!(cloud.files(), remote, "still nothing");
    let fresh = Device::new(Fence::Dev);
    let joined = cloud.link(&fresh);

    assert!(joined.is_err(), "a new device does not join");
    assert_eq!(cloud.files(), remote, "and changes nothing");
}
