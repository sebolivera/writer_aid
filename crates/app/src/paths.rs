//! Where one installation keeps its files.

use std::path::{Path, PathBuf};

/// The folders and files under the app's data folder (`dev/` inside it for debug builds).
///
/// `vault/` is the encrypted working copy that sync mirrors; `local/` never leaves the device.
#[derive(Clone, Debug)]
pub(crate) struct Paths {
    root: PathBuf,
    app: PathBuf,
}

impl Paths {
    /// The layout below `root`, which is the app's whole data folder (tests).
    #[cfg(test)]
    pub(crate) fn new(root: PathBuf) -> Self {
        Self::within(root.clone(), root)
    }

    /// The layout below `root`, a folder inside the app's data folder `app` (debug builds).
    pub(crate) const fn within(app: PathBuf, root: PathBuf) -> Self {
        Self { root, app }
    }

    /// The data folder itself.
    pub(crate) fn root(&self) -> &Path {
        &self.root
    }

    /// The app's whole data folder: `root`, or the folder holding it in debug builds.
    pub(crate) fn app(&self) -> &Path {
        &self.app
    }

    /// The encrypted working copy.
    pub(crate) fn vault(&self) -> PathBuf {
        self.root.join("vault")
    }

    /// Device-local files.
    pub(crate) fn local(&self) -> PathBuf {
        self.root.join("local")
    }

    /// This device's id and name.
    pub(crate) fn device(&self) -> PathBuf {
        self.local().join("device.json")
    }

    /// This device's [`wa_api::Settings`].
    pub(crate) fn settings(&self) -> PathBuf {
        self.local().join("settings.json")
    }

    /// The remote's kind, folder and Dropbox app key.
    pub(crate) fn remote(&self) -> PathBuf {
        self.local().join("remote.json")
    }

    /// The sync base for the current remote.
    pub(crate) fn sync_state(&self) -> PathBuf {
        self.local().join("sync-state.json")
    }

    /// The Dropbox refresh token, sealed with the vault key.
    pub(crate) fn dropbox_secret(&self) -> PathBuf {
        self.local().join("secrets").join("dropbox.bin")
    }

    /// Encrypted remote versions that could not become conflict copies.
    pub(crate) fn kept(&self) -> PathBuf {
        self.local().join("conflicts")
    }
}
