//! Property test: three devices and one remote converge, whatever goes missing.
//!
//! Versions carry real lineage, and conflict copies are real files. Every text, in every
//! place, has to exist exactly as it was, and **text that reached the remote never leaves
//! it**, until a writer who had it open in that place replaced it. That only excuses a text
//! while its replacement exists. Losses and backups destroy what they destroy, and nothing
//! more. A page with a tombstone left anywhere ends up purged, only conflict files are ever
//! deleted, every passphrase still works, and the rounds become quiet.

use proptest::prelude::*;

use super::model_world::World;
use crate::Fault;
use crate::layout::HEADER;
use crate::testkit::{GONE, passphrases, text};

/// How many devices there are.
pub(super) const DEVICES: usize = 3;

/// Pages created by the operations.
pub(super) const SLOTS: usize = 3;

/// One thing that happens to a device, the remote or the sync between them.
#[derive(Debug, Clone)]
pub(super) enum Op {
    Write(usize, usize),
    /// An edit by something that drops the stamp, or leaves the old one.
    BadStamp(usize, usize, bool),
    Purge(usize, usize),
    /// A writer edits or purges a conflict copy.
    EditCopy(usize, usize),
    PurgeCopy(usize, usize),
    Sync(usize),
    /// A round without the key.
    Locked(usize),
    Fail(Fault),
    /// The round stops after this many more remote calls.
    Cut(usize),
    /// Any one object vanishes, conflict copies included.
    LoseLocal(usize, usize),
    LoseRemote(usize),
    LoseLocalHeader(usize),
    /// The base is lost, as after relinking a location nothing proves.
    LoseBase(usize),
    Restart(usize),
    /// A copy of the device's files, and going back to one, with or without its base.
    Backup(usize),
    Restore(usize, bool),
    /// The second device becomes a clone of the first.
    Clone(usize, usize),
    /// The device starts over as a join that is not opened yet, and is opened.
    Rejoin(usize),
    Open(usize),
    /// A round while the remote is wiped, lost its header, or gets another one.
    Wiped(usize),
    Headless(usize),
    Swapped(usize, &'static [u8], usize),
    Passphrase(usize),
    Shadow(usize),
}

fn op() -> impl Strategy<Value = Op> {
    let fault = prop_oneof![
        Just(Fault::Offline),
        Just(Fault::Conflict),
        Just(Fault::LostReply)
    ];
    let device = || 0..DEVICES;
    let at = || (0..DEVICES, 0..SLOTS);
    let header = prop_oneof![Just(&b"foreign"[..]), Just(&b"damaged"[..])];
    let damage = prop_oneof![
        2 => (device(), 0..8_usize).prop_map(|(a, b)| Op::LoseLocal(a, b)),
        3 => (0..8_usize).prop_map(Op::LoseRemote),
        1 => device().prop_map(Op::LoseLocalHeader),
        1 => device().prop_map(Op::LoseBase),
        1 => device().prop_map(Op::Restart),
        1 => device().prop_map(Op::Backup),
        1 => (device(), any::<bool>()).prop_map(|(a, b)| Op::Restore(a, b)),
        1 => (device(), device()).prop_map(|(a, b)| Op::Clone(a, b)),
        2 => device().prop_map(Op::Rejoin),
    ];
    let location = prop_oneof![
        device().prop_map(Op::Wiped),
        device().prop_map(Op::Headless),
        (device(), header, 0..6_usize).prop_map(|(a, b, c)| Op::Swapped(a, b, c)),
    ];
    prop_oneof![
        8 => at().prop_map(|(replica, slot)| Op::Write(replica, slot)),
        2 => (at(), any::<bool>()).prop_map(|((a, b), c)| Op::BadStamp(a, b, c)),
        1 => at().prop_map(|(replica, slot)| Op::Purge(replica, slot)),
        3 => at().prop_map(|(a, b)| Op::EditCopy(a, b)),
        2 => at().prop_map(|(a, b)| Op::PurgeCopy(a, b)),
        14 => device().prop_map(Op::Sync),
        2 => device().prop_map(Op::Open),
        1 => device().prop_map(Op::Locked),
        1 => fault.prop_map(Op::Fail),
        2 => (0..10_usize).prop_map(Op::Cut),
        7 => damage,
        2 => location,
        1 => device().prop_map(Op::Passphrase),
        1 => (0..SLOTS).prop_map(Op::Shadow),
    ]
}

/// A stale copy is put back on the remote, then edited, before the other device syncs.
fn stale_edit() -> impl Strategy<Value = Vec<Op>> {
    let again = prop::collection::vec(op(), 0..12);
    (0..DEVICES, 0..SLOTS, again).prop_map(|(new, slot, rest)| {
        let old = (new + 1) % DEVICES;
        let mut ops = vec![Op::Write(new, slot), Op::Sync(new), Op::Sync(old)];
        ops.extend([Op::Write(new, slot), Op::Sync(new)]);
        ops.extend((0..4).map(Op::LoseRemote));
        ops.extend([Op::Sync(old), Op::Write(old, slot), Op::Sync(old)]);
        ops.extend(rest);
        ops
    })
}

fn run(ops: &[Op]) {
    let mut world = World::new();
    for op in ops {
        world.apply(op);
    }
    world.remote.heal();
    let purged = world.purged();
    for replica in (0..DEVICES).cycle().take(DEVICES * 10) {
        world.apply(&Op::Sync(replica));
        world.apply(&Op::Open(replica));
    }
    let remote = world.remote.inner.snapshot();
    for replica in &mut world.replicas {
        assert!(replica.files() == remote, "replica equals the remote");
        let last = replica.sync(&mut world.remote).unwrap();
        assert!(last.is_empty(), "converged rounds are quiet: {last:?}");
    }
    assert!(world.remote.deleted.is_empty(), "a file was deleted");
    for path in purged {
        assert!(text(&remote[&path]).starts_with(GONE), "{path} came back");
    }
    let opens = passphrases(&remote[HEADER]);
    for secret in &world.secrets {
        assert!(opens.contains(secret), "lost a passphrase");
    }
}

/// `WA_MODEL_CASES` cases (96 by default). Shrinking stops after a minute, so a failure,
/// or a mutant that makes rounds loop, is reported quickly.
fn cases() -> ProptestConfig {
    let cases = std::env::var("WA_MODEL_CASES").ok();
    ProptestConfig {
        max_shrink_time: 60_000,
        ..ProptestConfig::with_cases(cases.and_then(|it| it.parse().ok()).unwrap_or(96))
    }
}

proptest! {
    #![proptest_config(cases())]

    #[test]
    fn replicas_converge_and_lose_nothing(ops in prop::collection::vec(op(), 1..60)) {
        run(&ops);
    }

    #[test]
    fn a_stale_edit_put_back_loses_nothing(ops in stale_edit()) {
        run(&ops);
    }
}
