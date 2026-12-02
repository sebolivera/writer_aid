//! The steps of the unlock screen, what each shows, and the state its parts share.

use leptos::prelude::{Get, GetUntracked, RwSignal, Set};
use wa_api::{RemoteKind, SessionState};

use super::back::{Around, Back, back};
use crate::state::attempt::Attempt;
use crate::state::{AppState, Linking};

/// Which part of the screen shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Step {
    /// The welcome (no vault) or the passphrase (locked).
    #[default]
    Start,
    /// Choosing the passphrase of a new vault.
    Create,
    /// The new vault's recovery words.
    Words,
    /// Connecting to the vault of another device.
    Join,
    /// Recovering with the 24 words.
    Recover,
}

impl Step {
    /// Whether an open vault sends the writer on: not while making a new one.
    pub const fn may_leave(self) -> bool {
        matches!(self, Self::Start | Self::Join | Self::Recover)
    }
}

/// What the screen shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// Create, join or recover.
    Welcome,
    /// The passphrase of a new vault.
    Create,
    /// Its recovery words.
    Words,
    /// The join form.
    Join,
    /// An unfinished join.
    Finish,
    /// The passphrase.
    Locked,
    /// The recovery form.
    Recover,
    /// Nothing: the session is unknown, or the vault just opened.
    Nothing,
}

/// What `step` shows. Making or recovering a vault ignores the session, so news of it never
/// rebuilds (and empties) those parts.
pub const fn part(step: Step, state: Option<SessionState>, joining: bool) -> Part {
    match (step, state) {
        (Step::Create, _) => Part::Create,
        (Step::Words, _) => Part::Words,
        (Step::Recover, _) => Part::Recover,
        (Step::Start | Step::Join, Some(SessionState::NoVault)) if joining => Part::Finish,
        (Step::Join, Some(SessionState::NoVault)) => Part::Join,
        (Step::Start, Some(SessionState::NoVault)) => Part::Welcome,
        (Step::Start | Step::Join, Some(SessionState::Locked)) => Part::Locked,
        (Step::Start | Step::Join, Some(SessionState::Unlocked) | None) => Part::Nothing,
    }
}

/// The screen's step and the state its parts share. It outlives each part, so a call that
/// is still running always has somewhere to put its reply.
#[derive(Clone, Copy, Debug, Default)]
pub struct Flow {
    /// The step.
    pub step: RwSignal<Step>,
    /// The vault just arrived from another device.
    pub joined: RwSignal<bool>,
    /// A new vault's recovery words, until the writer kept them.
    pub words: RwSignal<Vec<String>>,
    /// The create call.
    pub create: Attempt,
    /// A recover call is running.
    pub recovering: RwSignal<bool>,
}

impl Flow {
    /// Does what Back does now; `true` leaves the app.
    pub fn go_back(self, app: AppState, linking: Linking) -> bool {
        let around = Around {
            state: app.session_state(),
            remote: app
                .sync
                .get_untracked()
                .map_or(RemoteKind::None, |status| status.remote),
            busy: self.create.busy.get_untracked()
                || self.recovering.get_untracked()
                || linking.attempt.busy.get_untracked(),
            entering: linking.entering.get_untracked(),
        };
        match back(self.step.get_untracked(), around) {
            Back::To(step) => self.step.set(step),
            Back::ToKey => linking.change_key(),
            Back::Stay => {},
            Back::KeepWords => app
                .toasts
                .show("These words are shown only once. Write them down first."),
            Back::StillJoining => app
                .toasts
                .show("This device is still joining. Finish here, or choose Stop joining."),
            Back::Exit => return true,
        }
        false
    }

    /// Whether Back must wait for a running create or recover call (tracked).
    pub fn is_busy(self) -> bool {
        self.create.busy.get() || self.recovering.get()
    }
}

#[cfg(test)]
mod tests {
    use wa_api::SessionState;

    use super::{Part, Step, part};

    #[test]
    fn session_news_never_replaces_a_new_vault() {
        for state in [
            SessionState::NoVault,
            SessionState::Locked,
            SessionState::Unlocked,
        ] {
            assert_eq!(
                part(Step::Create, Some(state), false),
                Part::Create,
                "{state:?}"
            );
            assert_eq!(
                part(Step::Words, Some(state), true),
                Part::Words,
                "{state:?}"
            );
        }
        let join = part(Step::Join, Some(SessionState::NoVault), true);
        assert_eq!(join, Part::Finish, "connected, still joining");
    }
}
