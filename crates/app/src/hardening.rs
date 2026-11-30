//! Process hardening at startup (ADR 0011): no core dumps that could hold decrypted text.

/// Turns off core dumps (`RLIMIT_CORE` 0) and marks the process not dumpable.
///
/// Not dumpable also stops other same-user processes from attaching a debugger. Android
/// debug builds stay dumpable so the platform debugger keeps working; they only open
/// synthetic vaults. Failures are logged and startup continues.
#[cfg(any(target_os = "linux", target_os = "android"))]
pub(crate) fn no_core_dumps() {
    use rustix::process::{Resource, Rlimit, setrlimit};
    let zero = Rlimit {
        current: Some(0),
        maximum: Some(0),
    };
    if let Err(err) = setrlimit(Resource::Core, zero) {
        log::warn!("core dumps could not be turned off: {err}");
    }
    if !(cfg!(target_os = "android") && cfg!(debug_assertions))
        && let Err(err) =
            rustix::process::set_dumpable_behavior(rustix::process::DumpableBehavior::NotDumpable)
    {
        log::warn!("the process could not be marked not dumpable: {err}");
    }
}

/// Other systems: nothing to do yet.
#[cfg(not(any(target_os = "linux", target_os = "android")))]
pub(crate) const fn no_core_dumps() {}

#[cfg(test)]
#[cfg(target_os = "linux")]
mod tests {
    use rustix::process::{DumpableBehavior, Resource, dumpable_behavior, getrlimit};

    #[test]
    fn core_dumps_end_up_off() {
        super::no_core_dumps();
        let limit = getrlimit(Resource::Core);
        assert_eq!(limit.current, Some(0), "no core file size");
        assert_eq!(limit.maximum, Some(0), "and it cannot be raised again");
        assert_eq!(
            dumpable_behavior().unwrap(),
            DumpableBehavior::NotDumpable,
            "not dumpable"
        );
    }
}
