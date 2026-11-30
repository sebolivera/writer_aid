//! The dev-vault fence (ADR 0009): debug builds touch only synthetic vaults, release builds
//! only real ones.

use std::path::{Path, PathBuf};
use std::time::Duration;

use wa_vault::{KdfParams, Profile, VaultError};

use crate::error::AppError;

/// How long one unlock of a new real vault should take on this device.
const REAL_UNLOCK_COST: Duration = Duration::from_millis(800);

/// Which vaults this build may create, open and sync.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fence {
    /// Debug builds: synthetic vaults under `dev/`, fast keys, demo data.
    Dev,
    /// Release builds: the writer's real vault.
    Release,
}

impl Fence {
    /// The fence of this build.
    pub(crate) const fn current() -> Self {
        if cfg!(debug_assertions) {
            Self::Dev
        } else {
            Self::Release
        }
    }

    /// The profile of the vaults this build creates.
    pub(crate) const fn profile(self) -> Profile {
        match self {
            Self::Dev => Profile::Synthetic,
            Self::Release => Profile::Real,
        }
    }

    /// Whether this build may open or sync a vault of `profile`.
    pub(crate) fn allows(self, profile: Profile) -> bool {
        self.profile() == profile
    }

    /// Refuses a vault this build must not touch.
    pub(crate) fn check(self, profile: Profile) -> Result<(), AppError> {
        if self.allows(profile) {
            return Ok(());
        }
        Err(AppError::unsupported(match self {
            Self::Dev => "development builds only open synthetic vaults",
            Self::Release => "this build does not open synthetic vaults",
        }))
    }

    /// Key derivation costs for a new passphrase.
    ///
    /// # Errors
    /// [`VaultError::Kdf`] when calibrating fails, usually for lack of memory.
    pub(crate) fn kdf(self) -> Result<KdfParams, VaultError> {
        match self {
            Self::Dev => Ok(KdfParams::fast_insecure()),
            Self::Release => KdfParams::calibrate(REAL_UNLOCK_COST),
        }
    }

    /// The folder holding everything, given the app's data folder.
    pub(crate) fn data_root(self, app_data: &Path) -> PathBuf {
        match self {
            Self::Dev => app_data.join("dev"),
            Self::Release => app_data.to_path_buf(),
        }
    }

    /// Whether a new vault starts with the demo world instead of the starter pages.
    pub(crate) const fn seeds_demo(self) -> bool {
        matches!(self, Self::Dev)
    }
}
