//! A re-key cut short by a lost connection or a crash: resumed with the new passphrase, or
//! cancelled with the old vault whole; and a stub the place lost, written again.

use wa_api::{ApiError, CancelRekey, GetRekey, RekeyStep, ResumeRekey};
use wa_vault::{Format, Moved};

use super::super::join::{body, save, unlock};
use super::super::lineage::{PAGE, pair, settle};
use super::super::remote::Cloud;
use super::flow::{confirm, start};
use super::{NEW, relock, sync};
use crate::fence::Fence;
use crate::tests::PASSPHRASE;

#[test]
fn a_rekey_cut_short_resumes_or_cancels_with_the_old_vault_whole() {
    let cloud = Cloud::default();
    let (laptop, _phone) = pair(&cloud);
    save(&laptop, PAGE, "Synced before the re-key.");
    sync(&laptop, &cloud);
    let before = cloud.raw();
    cloud.cut_after(12);
    let cut = start(&laptop);
    assert!(cut.is_err(), "{cut:?}");
    let status = laptop.ask(&GetRekey).unwrap();
    assert_eq!(status.step, RekeyStep::Copying);
    assert!(
        status.problem.is_some() && status.done < status.total,
        "{status:?}"
    );
    assert_eq!(
        cloud.files(),
        before
            .iter()
            .filter_map(|(p, b)| { Some((p.strip_prefix("v2/")?.to_owned(), b.clone())) })
            .collect(),
        "v2/ untouched"
    );
    cloud.heal();
    let laptop = laptop.restart(Fence::Dev);
    unlock(&laptop, PASSPHRASE).unwrap();
    assert_eq!(
        laptop.ask(&GetRekey).unwrap().step,
        RekeyStep::Copying,
        "after a crash"
    );
    let wrong = laptop.ask(&ResumeRekey {
        new: "not the new one at all".to_owned(),
    });
    assert!(matches!(wrong, Err(ApiError::BadSecret)), "{wrong:?}");
    laptop.manager.lock().live = Some(Box::new(cloud));
    let resumed = laptop
        .ask(&ResumeRekey {
            new: NEW.to_owned(),
        })
        .unwrap();
    assert_eq!(resumed.step, RekeyStep::Words);
    confirm(&laptop);
    assert_eq!(body(&laptop, PAGE), "Synced before the re-key.");
}

#[test]
fn a_cancelled_rekey_leaves_the_vault_as_it_was() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    settle(&[&laptop, &phone]);
    cloud.cut_after(5);
    start(&laptop).unwrap_err();
    cloud.heal();
    let status = laptop.ask(&CancelRekey).unwrap();
    assert_eq!(status.step, RekeyStep::Idle);
    assert_eq!(laptop.manager.paths.active(), Format::V2);
    relock(&laptop, PASSPHRASE).unwrap();
    sync(&laptop, &cloud);
    sync(&phone, &cloud);
    assert!(
        phone.ask(&wa_api::GetSession).unwrap().rekeyed.is_none(),
        "nothing to follow"
    );
}

#[test]
fn a_lost_stub_is_written_again() {
    let cloud = Cloud::default();
    let (laptop, _phone) = pair(&cloud);
    start(&laptop).unwrap();
    confirm(&laptop);
    cloud.discard("vault.json");
    sync(&laptop, &cloud);
    assert!(Moved::parse(&cloud.files()["vault.json"]).is_some(), "back");
}
