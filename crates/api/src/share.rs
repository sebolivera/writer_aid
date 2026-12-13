//! Text shared from other apps (Android share sheet) and the "New capture" shortcut.
//! Handled by the app shell.

use serde::{Deserialize, Serialize};

use crate::Call;

/// Takes what other apps shared since the last call: files it in the Inbox, or holds it.
///
/// While the vault is locked the text stays in memory only. The UI sends this at start,
/// whenever the app comes back to the screen, and after an unlock.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TakeShared;

/// What happened to shared text, safe to show (counts only).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SharedReport {
    /// Captures added to the Inbox since the last report.
    pub filed: u32,
    /// Texts waiting for an unlock, in memory only: lost if the app is closed first.
    pub held: u32,
    /// Oldest texts dropped because too many waited (more than 50). Missing before 0.5: none.
    #[serde(default)]
    pub dropped: u32,
    /// The "New capture" shortcut was used: open the capture screen.
    pub open_capture: bool,
}

impl Call for TakeShared {
    const NAME: &'static str = "share.take";
    type Reply = SharedReport;
}
