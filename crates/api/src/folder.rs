//! The native folder picker, shown by the app (desktop) so the UI needs no dialog permission.

use serde::{Deserialize, Serialize};

use crate::Call;

/// Shows the native folder picker titled `title`; answers the chosen absolute path,
/// `None` when the writer cancels. `Unsupported` on Android.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PickFolder {
    /// Title of the picker window.
    pub title: String,
}

impl Call for PickFolder {
    const NAME: &'static str = "folder.pick";
    type Reply = Option<String>;
}
