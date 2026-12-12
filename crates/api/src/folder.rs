//! Calls the shell answers with the system itself: the native folder picker (desktop, so the
//! UI needs no dialog permission) and opening a web link in the browser.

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

/// Opens a link the writer chose ("Open link" in the editor) in the system browser or
/// mail app. Only `http://`, `https://` and `mailto:` addresses; others are `Invalid`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenLink {
    /// The address, as written in the text.
    pub url: String,
}

impl Call for OpenLink {
    const NAME: &'static str = "link.open";
    type Reply = ();
}
