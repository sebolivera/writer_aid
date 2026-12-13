//! Where one installation keeps its files.

use std::path::{Path, PathBuf};

use wa_sync::{FORMAT_DIR, FORMAT3_DIR};
use wa_vault::Format;

/// Written in `v3/local/` once this device followed a re-key: from then on `v3/` is used.
const ACTIVE: &str = "active";

/// The folders and files under the app's data folder (`dev/` inside it for debug builds).
///
/// Everything of a vault format lives in its own folder, `v2/` or `v3/` once this device
/// followed a re-key (ADR 0014, 0020), so a build of another format never sees it:
/// `<format>/vault/` is the encrypted working copy that sync mirrors; `<format>/local/`
/// never leaves the device. This device's id, settings and remote stay in `v2/local/`.
#[derive(Clone, Debug)]
pub(crate) struct Paths {
    root: PathBuf,
    app: PathBuf,
    forced: Option<Format>,
}

impl Paths {
    /// The layout below `root`, which is the app's whole data folder (tests).
    #[cfg(test)]
    pub(crate) fn new(root: PathBuf) -> Self {
        Self::within(root.clone(), root)
    }

    /// The layout below `root`, a folder inside the app's data folder `app` (debug builds).
    pub(crate) const fn within(app: PathBuf, root: PathBuf) -> Self {
        Self {
            root,
            app,
            forced: None,
        }
    }

    /// The same layout, for the folder of `format` whichever is in use.
    pub(crate) fn of(&self, format: Format) -> Self {
        Self {
            forced: Some(format),
            ..self.clone()
        }
    }

    /// The format in use: 3 once this device followed a re-key.
    pub(crate) fn active(&self) -> Format {
        self.forced.unwrap_or_else(|| {
            let marker = self.root.join(FORMAT3_DIR).join("local").join(ACTIVE);
            if marker.is_file() {
                Format::V3
            } else {
                Format::V2
            }
        })
    }

    /// The file whose presence makes format 3 the one in use.
    pub(crate) fn active_marker(&self) -> PathBuf {
        self.of(Format::V3).local().join(ACTIVE)
    }

    /// The data folder itself.
    pub(crate) fn root(&self) -> &Path {
        &self.root
    }

    /// The app's whole data folder: `root`, or the folder holding it in debug builds.
    pub(crate) fn app(&self) -> &Path {
        &self.app
    }

    /// What stays with the device whichever format is in use: `v2/local/`.
    fn shared(&self) -> PathBuf {
        self.root.join(FORMAT_DIR).join("local")
    }

    /// Everything of the vault format in use.
    pub(crate) fn format(&self) -> PathBuf {
        let dir = match self.active() {
            Format::V2 => FORMAT_DIR,
            Format::V3 => FORMAT3_DIR,
        };
        self.root.join(dir)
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
        self.shared().join("device.json")
    }

    /// This device's [`wa_api::Settings`].
    pub(crate) fn settings(&self) -> PathBuf {
        self.shared().join("settings.json")
    }

    /// The remote's kind, folder and Dropbox app key.
    pub(crate) fn remote(&self) -> PathBuf {
        self.shared().join("remote.json")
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
