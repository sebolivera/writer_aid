//! What a `Vault` shows in logs: where and which vault, never a key.

use core::fmt;

use super::Vault;

impl fmt::Debug for Vault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Vault")
            .field("dir", &self.dir)
            .field("vault_id", &self.vault_id())
            .field("format", &self.format())
            .field("profile", &self.profile())
            .field("retired", &self.retired)
            .finish_non_exhaustive()
    }
}
