//! Padmé padding: a padded size reveals only O(log log n) bits of the real size.

/// Largest payload one envelope holds: 64 MiB.
pub const MAX_PAYLOAD: usize = 64 << 20;

/// Smallest padded plaintext, so every short object looks alike.
pub(crate) const MIN_PADDED: usize = 4096;

/// Bytes of the little-endian length that precedes the payload.
pub(crate) const LENGTH_PREFIX: usize = 4;

/// Rounds `len` up to the next Padmé size, or `None` on overflow.
pub(crate) const fn padme(len: usize) -> Option<usize> {
    if len < 2 {
        return Some(len);
    }
    let exponent = len.ilog2();
    let low_bits = exponent - (exponent.ilog2() + 1);
    let mask = (1_usize << low_bits) - 1;
    match len.checked_add(mask) {
        Some(raised) => Some(raised & !mask),
        None => None,
    }
}

/// Plaintext size for a payload of `payload_len` bytes, or `None` above [`MAX_PAYLOAD`].
pub(crate) const fn padded_len(payload_len: usize) -> Option<usize> {
    if payload_len > MAX_PAYLOAD {
        return None;
    }
    let total = payload_len + LENGTH_PREFIX;
    if total <= MIN_PADDED {
        Some(MIN_PADDED)
    } else {
        padme(total)
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::{ProptestConfig, proptest};

    use super::{MAX_PAYLOAD, MIN_PADDED, padded_len, padme};

    #[test]
    fn known_sizes() {
        for (len, expected) in [
            (9, 10),
            (100, 104),
            (1000, 1024),
            (5000, 5120),
            (10_000, 10_240),
        ] {
            assert_eq!(padme(len), Some(expected), "padme({len})");
        }
        assert_eq!(
            padme(1_000_000),
            Some(1_015_808),
            "large sizes keep 5 significant bits"
        );
    }

    #[test]
    fn floor_and_limits() {
        assert_eq!(
            padded_len(0),
            Some(MIN_PADDED),
            "empty payload still fills the floor"
        );
        assert_eq!(
            padded_len(4092),
            Some(4096),
            "4 length bytes + 4092 fit exactly"
        );
        assert_eq!(
            padded_len(4093),
            Some(4352),
            "one byte more jumps to the next step"
        );
        assert!(
            padded_len(MAX_PAYLOAD).is_some(),
            "the largest payload pads"
        );
        assert_eq!(
            padded_len(MAX_PAYLOAD + 1),
            None,
            "beyond the limit is refused"
        );
    }

    fn check_bounds(len: usize) {
        let padded = padme(len).unwrap();
        assert!(padded >= len, "never shrinks");
        assert_eq!(padme(padded), Some(padded), "a padded size is stable");
        assert!(
            (padded - len) * 16 < len,
            "overhead below 1/16 above the floor"
        );
        assert!(padme(len + 1).unwrap() >= padded, "monotonic");
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(512))]

        #[test]
        fn overhead_is_small(len in MIN_PADDED..=MAX_PAYLOAD + 4) {
            check_bounds(len);
        }
    }
}
