//! What Back does on each step; the on-screen Back and the system Back share it.

use wa_api::{RemoteKind, SessionState};

use super::flow::Step;

/// What surrounds the step when Back is pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Around {
    /// Where the session stands.
    pub state: Option<SessionState>,
    /// The place this device syncs with, or is joining.
    pub remote: RemoteKind,
    /// A create, recover or connect call is running.
    pub busy: bool,
    /// The sign-in is at its code.
    pub entering: bool,
}

/// What Back does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Back {
    /// Shows this step.
    To(Step),
    /// From the Dropbox code to the App key; the sign-in keeps waiting.
    ToKey,
    /// Stays: a call is running, or the screen is about to change.
    Stay,
    /// Stays until the words are kept.
    KeepWords,
    /// Stays: the join is not finished.
    StillJoining,
    /// Leaves the app.
    Exit,
}

/// What Back does on `step`. Only the welcome and the locked vault leave the app.
pub const fn back(step: Step, around: Around) -> Back {
    if around.busy {
        return Back::Stay;
    }
    match step {
        Step::Words => Back::KeepWords,
        Step::Create | Step::Recover => Back::To(Step::Start),
        Step::Start | Step::Join => match around.state {
            Some(SessionState::Locked) => Back::Exit,
            Some(SessionState::Unlocked) | None => Back::Stay,
            Some(SessionState::NoVault) => from_no_vault(step, around),
        },
    }
}

const fn from_no_vault(step: Step, around: Around) -> Back {
    match (around.remote, step) {
        (RemoteKind::Dropbox, _) | (RemoteKind::None, Step::Join) if around.entering => Back::ToKey,
        (RemoteKind::None, Step::Join) => Back::To(Step::Start),
        (RemoteKind::None, _) => Back::Exit,
        (RemoteKind::Dropbox | RemoteKind::Folder, _) => Back::StillJoining,
    }
}

#[cfg(test)]
mod tests {
    use wa_api::{RemoteKind, SessionState};

    use super::super::flow::Step;
    use super::{Around, Back, back};

    const EVERY: [Step; 5] = [
        Step::Start,
        Step::Create,
        Step::Words,
        Step::Join,
        Step::Recover,
    ];
    const NEW: Around = Around {
        state: Some(SessionState::NoVault),
        remote: RemoteKind::None,
        busy: false,
        entering: false,
    };

    #[test]
    fn a_new_vault_stays_until_its_words_are_kept() {
        assert!(!Step::Create.may_leave(), "create may still be running");
        assert!(!Step::Words.may_leave(), "the words are on screen");
        for step in [Step::Start, Step::Join, Step::Recover] {
            assert!(step.may_leave(), "{step:?}");
        }
        for state in [SessionState::Unlocked, SessionState::Locked] {
            let around = Around {
                state: Some(state),
                ..NEW
            };
            assert_eq!(back(Step::Words, around), Back::KeepWords, "{state:?}");
        }
    }

    #[test]
    fn a_running_call_is_never_interrupted() {
        let around = Around { busy: true, ..NEW };
        for step in EVERY {
            assert_eq!(back(step, around), Back::Stay, "{step:?}");
        }
    }

    #[test]
    fn each_step_goes_to_the_one_before() {
        for step in [Step::Create, Step::Join, Step::Recover] {
            assert_eq!(back(step, NEW), Back::To(Step::Start), "{step:?}");
        }
        let code = Around {
            entering: true,
            ..NEW
        };
        assert_eq!(back(Step::Join, code), Back::ToKey, "code, then key");
        assert_eq!(back(Step::Start, code), Back::Exit, "the welcome has none");
    }

    #[test]
    fn only_the_welcome_and_the_locked_vault_leave() {
        for step in EVERY {
            let leaves = back(step, NEW) == Back::Exit;
            assert_eq!(leaves, step == Step::Start, "{step:?}");
        }
        let locked = Around {
            state: Some(SessionState::Locked),
            entering: true,
            ..NEW
        };
        assert_eq!(back(Step::Start, locked), Back::Exit, "locked");
        for remote in [RemoteKind::Dropbox, RemoteKind::Folder] {
            let joining = Around { remote, ..NEW };
            assert_eq!(back(Step::Start, joining), Back::StillJoining, "{remote:?}");
        }
        let relinking = Around {
            remote: RemoteKind::Dropbox,
            entering: true,
            ..NEW
        };
        assert_eq!(back(Step::Start, relinking), Back::ToKey, "linking again");
    }
}
