//! Where one installation keeps its files.

use std::path::{Path, PathBuf};

/// The folders and files under the app's data folder (`dev/` inside it for debug builds).
///
/// Everything of this vault format lives in its own folder `v2/` (ADR 0014), so a build of
/// another format never sees it: `v2/vault/` is the encrypted working copy that sync
/// mirrors; `v2/local/` never leaves the device.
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

    /// Everything of this vault format.
    pub(crate) fn format(&self) -> PathBuf {
        self.root.join(wa_sync::FORMAT_DIR)
    }

    /// The encrypted working copy.
    pub(crate) fn vault(&self) -> PathBuf {
        self.format().join("vault")
    }

    /// Device-local files.
    pub(crate) fn local(&self) -> PathBuf {
        self.format().join("local")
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

    /// Present while every object in the vault folder came from joining (see `sync/join.rs`).
    pub(crate) fn join_marker(&self) -> PathBuf {
        self.local().join("joining")
    }

    /// The Dropbox refresh token, sealed with the vault key.
    pub(crate) fn dropbox_secret(&self) -> PathBuf {
        self.local().join("secrets").join("dropbox.bin")
    }

    /// The fingerprint unlock slot (ADR 0023); Android only, never synced.
    pub(crate) fn biometric(&self) -> PathBuf {
        self.local().join("biometric.json")
    }

    /// Encrypted versions that could not become conflict copies, or gave way during a join.
    pub(crate) fn kept(&self) -> PathBuf {
        self.local().join("conflicts")
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::Paths;

    /// The Android privacy shield reads the settings before Rust runs, from its own copy of
    /// their path (`SETTINGS` in `PrivacyShield.kt`): both must name the same file.
    #[test]
    fn the_privacy_shield_reads_the_settings_file_rust_writes() {
        let file = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("gen/android/app/src/main/java/dev/writeraid/app/PrivacyShield.kt");
        let source = std::fs::read_to_string(file).unwrap();
        let (_, list) = source
            .split_once("SETTINGS = listOf(")
            .expect("a SETTINGS list");
        let (list, _) = list.split_once(')').unwrap();
        let kotlin: Vec<&str> = list.split('"').skip(1).step_by(2).collect();
        let root = PathBuf::from("/data");
        let settings = Paths::new(root.clone()).settings();
        let rust: Vec<String> = settings
            .strip_prefix(&root)
            .unwrap()
            .iter()
            .map(|part| part.to_str().unwrap().to_owned())
            .collect();
        assert_eq!(kotlin, rust, "PrivacyShield.kt and Paths::settings differ");
    }
}
