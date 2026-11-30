//! Argon2id costs, their calibration, and the passphrase to key-encryption-key step.

use std::time::{Duration, Instant};

use argon2::{Algorithm, Argon2, Block, Params, Version};
use zeroize::{Zeroize as _, Zeroizing};

use crate::error::VaultError;
use crate::header::Profile;
use crate::keys::KEY_LEN;

const MAX_LANES: u32 = 64;
const MAX_ITERATIONS: u32 = 64;
const MAX_MEMORY_KIB: u32 = 2 << 20;
const CALIBRATION_CAP: u32 = 10;
const FLOOR: KdfParams = KdfParams {
    memory_kib: 64 << 10,
    iterations: 3,
    lanes: 4,
};

/// Argon2id costs of one passphrase keyslot.
///
/// [`Default`] is the floor for real vaults: 64 MiB, 3 passes, 4 lanes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct KdfParams {
    /// Memory per derivation, in KiB.
    pub memory_kib: u32,
    /// Passes over that memory.
    pub iterations: u32,
    /// Lanes (parallelism degree).
    pub lanes: u32,
}

impl Default for KdfParams {
    fn default() -> Self {
        FLOOR
    }
}

impl KdfParams {
    /// Tiny costs (256 KiB, 1 pass, 1 lane) for tests and synthetic vaults; real vaults refuse them.
    pub const fn fast_insecure() -> Self {
        Self {
            memory_kib: 256,
            iterations: 1,
            lanes: 1,
        }
    }

    /// The floor with more passes, until one derivation here takes at least `target`.
    ///
    /// Stops at 10 passes; never returns less than the floor.
    ///
    /// # Errors
    /// [`VaultError::Kdf`] if a derivation fails, usually for lack of memory.
    pub fn calibrate(target: Duration) -> Result<Self, VaultError> {
        FLOOR.raised_until(target, CALIBRATION_CAP)
    }

    /// Whether these costs reach the floor that real vaults require.
    pub const fn meets_floor(&self) -> bool {
        self.memory_kib >= FLOOR.memory_kib && self.iterations >= FLOOR.iterations
    }

    /// Accepts costs that are in range and, for real vaults, at least the floor.
    pub(crate) const fn check(&self, profile: Profile) -> Result<(), VaultError> {
        if self.is_sane() && (matches!(profile, Profile::Synthetic) || self.meets_floor()) {
            Ok(())
        } else {
            Err(VaultError::KdfSettings)
        }
    }

    /// Whether the costs are within the bounds accepted from any header.
    pub(crate) const fn is_sane(&self) -> bool {
        self.lanes >= 1
            && self.lanes <= MAX_LANES
            && self.iterations >= 1
            && self.iterations <= MAX_ITERATIONS
            && self.memory_kib >= 8 * self.lanes
            && self.memory_kib <= MAX_MEMORY_KIB
    }

    /// Stretches `passphrase` into a 256-bit key-encryption key; wipes Argon2's memory after.
    pub(crate) fn derive(
        &self,
        passphrase: &[u8],
        salt: &[u8; 16],
    ) -> Result<Zeroizing<[u8; KEY_LEN]>, VaultError> {
        if !self.is_sane() {
            return Err(VaultError::KdfSettings);
        }
        let params = Params::new(self.memory_kib, self.iterations, self.lanes, Some(KEY_LEN))
            .map_err(|_err| VaultError::KdfSettings)?;
        let mut blocks = Vec::new();
        blocks
            .try_reserve_exact(params.block_count())
            .map_err(|_err| VaultError::Kdf)?;
        blocks.resize(params.block_count(), Block::new());
        let mut kek = Zeroizing::new([0_u8; KEY_LEN]);
        let result = Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
            .hash_password_into_with_memory(passphrase, salt, kek.as_mut_slice(), &mut blocks);
        for block in &mut blocks {
            block.as_mut().zeroize();
        }
        result.map_err(|_err| VaultError::Kdf)?;
        Ok(kek)
    }

    fn raised_until(self, target: Duration, cap: u32) -> Result<Self, VaultError> {
        let mut params = self;
        loop {
            let started = Instant::now();
            params.derive(b"writer-aid calibration", &[0; 16])?;
            let elapsed = started.elapsed();
            if elapsed >= target || params.iterations >= cap {
                return Ok(params);
            }
            params.iterations = next_iterations(params.iterations, elapsed, target).min(cap);
        }
    }
}

fn next_iterations(current: u32, elapsed: Duration, target: Duration) -> u32 {
    let wanted = target
        .as_nanos()
        .saturating_mul(u128::from(current))
        .div_ceil(elapsed.as_nanos().max(1));
    u32::try_from(wanted)
        .unwrap_or(u32::MAX)
        .max(current.saturating_add(1))
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{FLOOR, KdfParams, next_iterations};
    use crate::error::VaultError;
    use crate::header::Profile;

    #[test]
    fn derivation_is_deterministic_and_salted() {
        let fast = KdfParams::fast_insecure();
        let first = fast.derive(b"passphrase", &[1; 16]).unwrap();
        assert_eq!(
            *first,
            *fast.derive(b"passphrase", &[1; 16]).unwrap(),
            "same input"
        );
        assert_ne!(
            *first,
            *fast.derive(b"passphrase", &[2; 16]).unwrap(),
            "salt matters"
        );
        assert_ne!(
            *first,
            *fast.derive(b"Passphrase", &[1; 16]).unwrap(),
            "passphrase matters"
        );
    }

    #[test]
    fn floor_rules() {
        assert_eq!(KdfParams::default(), FLOOR, "default is the floor");
        assert!(
            matches!(KdfParams::default().check(Profile::Real), Ok(())),
            "floor is enough"
        );
        let fast = KdfParams::fast_insecure();
        assert!(
            matches!(fast.check(Profile::Real), Err(VaultError::KdfSettings)),
            "too weak"
        );
        assert!(
            matches!(fast.check(Profile::Synthetic), Ok(())),
            "fine for synthetic data"
        );
        let absurd = KdfParams {
            memory_kib: u32::MAX,
            ..FLOOR
        };
        assert!(
            matches!(absurd.derive(b"x", &[0; 16]), Err(VaultError::KdfSettings)),
            "bounded"
        );
    }

    #[test]
    fn calibration_raises_passes_up_to_the_cap() {
        let fast = KdfParams::fast_insecure();
        assert_eq!(
            fast.raised_until(Duration::ZERO, 10).unwrap(),
            fast,
            "target already met"
        );
        let capped = fast.raised_until(Duration::from_secs(3600), 10).unwrap();
        assert_eq!(capped.iterations, 10, "stops at the cap");
        assert_eq!(
            next_iterations(3, Duration::from_millis(100), Duration::from_secs(1)),
            30,
            "scales"
        );
        assert_eq!(
            next_iterations(3, Duration::from_secs(1), Duration::from_secs(1)),
            4,
            "grows"
        );
    }

    #[test]
    fn calibrate_never_goes_below_the_floor() {
        let params = KdfParams::calibrate(Duration::ZERO).unwrap();
        assert_eq!(params, FLOOR, "a zero target keeps the floor");
        assert!(params.meets_floor(), "floor holds");
    }
}
